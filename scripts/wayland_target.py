"""Opt-in native input test. Only report events in this disposable GTK window."""
import gi
gi.require_version('Gtk', '3.0')
from gi.repository import Gtk, Gdk, GLib
import os

assert 'Wayland' in type(Gdk.Display.get_default()).__name__
window = Gtk.Window(title="声羽 · Wayland 键鼠自检")
box = Gtk.EventBox()
label = Gtk.Label()
label.set_markup('<span size="xx-large" weight="bold">声羽  ·  Wayland 键鼠自检</span>\n\n请将鼠标留在此窗口内。测试后自动关闭。')
label.set_justify(Gtk.Justification.CENTER)
stack=Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
entry=Gtk.Entry()
stack.pack_start(label,True,True,0)
stack.pack_start(entry,False,False,0)
box.add(stack)
window.add(box)
box.set_events(Gdk.EventMask.ALL_EVENTS_MASK)
state = [None, False]
def enter(widget,event):
    state[1] = True
def leave(widget,event):
    state[1] = False
def seen(name):
    if name == state[0]:
        print(name,flush=True)
        state[0]=None
        GLib.timeout_add(100, request)
    return True
def key(widget,event):
    if event.keyval==Gdk.KEY_Escape:
        Gtk.main_quit()
    if event.keyval==Gdk.KEY_Left:
        return seen("left")
    return False
def request():
    if not steps:
        print("done",flush=True)
        Gtk.main_quit()
        return False
    if not window.is_active() or not window.has_toplevel_focus() or (not state[1] and steps[0] in ("click","scroll")):
        return True
    child,x,y,_=box.get_window().get_device_position(window.get_display().get_default_seat().get_pointer())
    if steps[0] in ("click","scroll") and not (35<x<box.get_allocated_width()-35 and 35<y<box.get_allocated_height()-35):
        return True
    if steps[0]=='text':
        entry.grab_focus()
        if not entry.has_focus():return True
    state[0]=steps.pop(0)
    print("ready "+state[0],flush=True)
    return False
steps=['left','move','scroll','click']
if os.getenv('VOXWING_TEST_PASTE')=='1':
    steps.insert(1,'text')
entry.connect('changed',lambda e:seen('text') if e.get_text()=='声羽键盘' else None)
box.connect('enter-notify-event',enter)
box.connect('leave-notify-event',leave)
box.connect('motion-notify-event',lambda *args:seen('move'))
box.connect('scroll-event',lambda *args:seen('scroll'))
box.connect('button-release-event',lambda _,e:e.button==1 and seen('click'))
window.connect('key-press-event',key)
window.connect('destroy',lambda *_: Gtk.main_quit())
window.set_default_size(990,580)
window.maximize()
window.set_modal(True)
window.show_all()
window.present()
box.set_can_focus(True)
box.grab_focus()
GLib.timeout_add(4000 if os.getenv("WAYLAND_DISPLAY")=="wayland-vox" else 550,request)
GLib.timeout_add_seconds(14,Gtk.main_quit)
Gtk.main()
