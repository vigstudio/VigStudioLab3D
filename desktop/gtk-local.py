"""Expose installed GTK runtime libraries to gtk-rs without root or changing the system."""
from pathlib import Path
import subprocess
base=Path('target/gtk').resolve()
for p in ('pc','lib'):(base/p).mkdir(parents=True,exist_ok=True)
libs={s.split()[0]:s.split()[-1] for s in subprocess.check_output(['ldconfig','-p'],text=True).splitlines() if '=>' in s and 'x86-64' in s}
for name,lib in [('dbus-1','dbus-1'),('glib-2.0','glib-2.0'),('gobject-2.0','gobject-2.0'),('gio-2.0','gio-2.0'),('gio-unix-2.0','gio-2.0'),('gdk-pixbuf-2.0','gdk_pixbuf-2.0'),('pango','pango-1.0'),('pangocairo','pangocairo-1.0'),('cairo','cairo'),('cairo-gobject','cairo-gobject'),('atk','atk-1.0'),('gdk-3.0','gdk-3'),('gtk+-3.0','gtk-3'),('gdk-x11-3.0','gdk-3'),('gtk+-x11-3.0','gtk-3'),('webkit2gtk-4.1','webkit2gtk-4.1'),('javascriptcoregtk-4.1','javascriptcoregtk-4.1'),('libsoup-3.0','soup-3.0'),('xdo','xdo'),('ayatana-appindicator3-0.1','ayatana-appindicator3')]:
 f='lib'+lib+'.so'
 if (base/"pc"/(name+".pc")).exists():continue
 src=next((v for k,v in libs.items() if k.startswith(f+'.')),None)
 if not src: print('missing',lib);continue
 package=subprocess.check_output(['dpkg-query','-S','*'+Path(src).name],text=True).split(':')[0]
 version=subprocess.check_output(['dpkg-query','-W','-f=${Version}',package],text=True).split(':')[-1].split('-')[0].split('+')[0]
 target=base/'lib'/f
 if not target.exists():target.symlink_to(src)
 (base/'pc'/(name+'.pc')).write_text(f'Name: {name}\nDescription: {package} installed runtime\nVersion: {version}\nLibs: -L{base}/lib -l{lib}\n')
