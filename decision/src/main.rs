//! Single request Laya evaluator. No desktop access, generated text or service.
use anyhow::{Context, Result, ensure};
use ort::{session::Session, value::Tensor};
use std::{io::Read, path::PathBuf};
use tokenizers::Tokenizer;

#[path = "../../common/components.rs"]
#[allow(dead_code)]
mod components;

const NONE: &str = "无匹配";
const QUESTION: &str = "choice question: 用户想使用哪个功能？没有匹配时选无匹配。";
const BOS: i64 = 2;
const SEP: i64 = 1;
const MASK: i64 = 4;

fn encode(tok: &Tokenizer, text: &str) -> Result<Vec<i64>> {
    let tokens = tok
        .encode(text, false)
        .map_err(|_| anyhow::anyhow!("无法分词"))?;
    let ids = tokens.get_ids();
    ensure!(
        !ids.is_empty() && ids.iter().all(|id| *id > 4),
        "不支持特殊标记"
    );
    Ok(ids.iter().copied().map(i64::from).collect())
}

fn scores(
    session: &mut Session,
    question: &[i64],
    options: &[Vec<i64>],
    state: &[i64],
) -> Result<Vec<f32>> {
    let mut input = vec![BOS];
    input.extend_from_slice(question);
    input.push(SEP);
    let mut pos = Vec::with_capacity(options.len());
    for option in options {
        pos.push(input.len() as i64);
        input.push(MASK);
        input.extend_from_slice(option);
    }
    input.push(SEP);
    ensure!(input.len() <= 256, "候选过长");
    input.extend_from_slice(state);
    input.push(SEP);
    let n = input.len();
    let k = pos.len();
    ensure!(n <= 1024, "指令过长");
    let result = session.run(ort::inputs![
        "input_ids"=>Tensor::from_array(([1,n],input))?,
        "attention_mask"=>Tensor::from_array(([1,n],vec![1_i64;n]))?,
        "marker_pos"=>Tensor::from_array(([1,k],pos))?,
        "marker_mask"=>Tensor::from_array(([1,k],vec![true;k]))?,
        "qtype"=>Tensor::from_array(([1],vec![0_i64]))?
    ])?;
    let (shape, data) = result
        .get("logits")
        .context("缺少分类结果")?
        .try_extract_tensor::<f32>()?;
    ensure!(
        shape[..] == [1, k as i64] && data.iter().all(|s| s.is_finite()),
        "决策输出无效"
    );
    let max = data.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<_> = data.iter().map(|x| (x - max).exp()).collect();
    let norm = exps.iter().sum::<f32>();
    Ok(exps.into_iter().map(|x| x / norm).collect())
}

// An order-sensitive decision is a clarification. These are score cutoffs,
// not a claim about the probability of success in a desktop application.
fn consensus(first: &[f32], second: &[f32]) -> Option<usize> {
    fn best(scores: &[f32]) -> Option<usize> {
        scores
            .iter()
            .enumerate()
            .find(|(_, p)| **p >= 0.62)
            .map(|(i, _)| i)
    }
    let idx = best(first)?;
    if idx + 1 == first.len() || best(second)? != idx || (first[idx] + second[idx]) * 0.5 < 0.78 {
        None
    } else {
        Some(idx)
    }
}

// Keep an explicit lexical anchor for English ASR. An unrelated command
// can still receive two high scores if the same distractor wins both passes.
fn anchored(request: &str, label: &str) -> bool {
    if !request.is_ascii() || !label.is_ascii() {
        return true;
    }
    let label = label.to_ascii_lowercase();
    let request = request.to_ascii_lowercase();
    let split = |c: char| !c.is_ascii_alphanumeric();
    request.split(split).any(|word| {
        word.len() > 2
            && !matches!(
                word,
                "the"
                    | "this"
                    | "that"
                    | "and"
                    | "for"
                    | "some"
                    | "want"
                    | "would"
                    | "like"
                    | "click"
                    | "show"
                    | "open"
                    | "select"
                    | "button"
                    | "please"
                    | "with"
                    | "can"
                    | "could"
                    | "you"
            )
            && label
                .split(split)
                .any(|term| term.trim_end_matches('s') == word.trim_end_matches('s'))
    })
}
fn choose(request: &str, labels: &[String]) -> Result<Option<usize>> {
    ensure!(
        (1..=18).contains(&labels.len()) && !request.is_empty(),
        "无可用目标"
    );
    let folder = std::env::var_os("VOXWING_DECISION_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| components::root().join("decision"));
    let tok = Tokenizer::from_file(folder.join("tokenizer.json"))
        .map_err(|_| anyhow::anyhow!("分词器不可用"))?;
    ensure!(
        tok.token_to_id("<mask>") == Some(MASK as u32)
            && tok.token_to_id("<bos>") == Some(BOS as u32)
            && tok.token_to_id("<eos>") == Some(SEP as u32),
        "分词器与模型不匹配"
    );
    let (prompt, none) = if request.is_ascii() {
        (
            "choice question: Which action does the user want? Choose no match if none applies.",
            "No match",
        )
    } else {
        (QUESTION, NONE)
    };
    let question = encode(&tok, prompt)?;
    let state = encode(&tok, request)?;
    let mut options = Vec::new();
    let budget = (254 - question.len()) / (labels.len() + 1) - 1;
    for label in labels.iter().map(String::as_str).chain([none]) {
        let mut token = encode(&tok, &format!(" {label}"))?;
        token.truncate(budget.min(48));
        if options.contains(&token) {
            return Ok(None);
        }
        options.push(token);
    }
    drop(tok);
    let lib = components::library().canonicalize()?;
    ort::init_from(lib.to_string_lossy()).commit()?;
    let mut session = Session::builder()?
        .with_intra_threads(4)?
        .with_inter_threads(1)?
        .with_intra_op_spinning(false)?
        .with_inter_op_spinning(false)?
        .commit_from_file(folder.join("model-int8.onnx"))?;
    let first = scores(&mut session, &question, &options, &state)?;
    options.reverse();
    let mut second = scores(&mut session, &question, &options, &state)?;
    second.reverse();
    Ok(consensus(&first, &second).filter(|i| anchored(request, &labels[*i])))
}

fn main() -> Result<()> {
    let (request, labels): (String, Vec<String>) =
        serde_json::from_reader(std::io::stdin().lock().take(16384))?;
    let selected = choose(&request, &labels)?;
    println!("{}", serde_json::to_string(&selected)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_selection_needs_evidence() {
        assert!(anchored("show my orders", "View orders"));
        assert!(anchored("I'd like some music", "Play music"));
        assert!(!anchored("switch the lights off", "Profile settings"));
        assert!(!anchored("click the sand button", "The order button"));
    }
    #[test]
    fn reject_unstable_weak_and_none() {
        assert_eq!(consensus(&[0.9, 0.1], &[0.8, 0.2]), Some(0));
        assert_eq!(consensus(&[0.2, 0.8], &[0.1, 0.9]), None);
        assert_eq!(consensus(&[0.9, 0.1], &[0.1, 0.9]), None);
        assert_eq!(consensus(&[0.67, 0.33], &[0.62, 0.38]), None);
    }
}
