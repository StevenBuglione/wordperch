import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/reading_tray.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'display_options.dart';
import 'focus/appearance.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'page_display.dart';
import 'page_toned.dart';
import 'reading_session.dart';
import 'themes/sheet.dart';
import 'xray.dart';

class ReadingTools {
  const ReadingTools(this.session, this.book, this.r);
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  void mode(BuildContext context) => sheet(
    context,
    context.words.clientReadingMode,
    Column(
      children: [
        for (final next in [false, true])
          ListTile(
            leading: WpGlyph(
              next ? Icons.center_focus_strong : Icons.menu_book_outlined,
            ),
            title: Text(
              next ? context.words.settingsFocus : context.words.settingsPage,
            ),
            autofocus:
                displayOf(context).couch && !r.listening && r.focus == next,
            trailing: !r.listening && r.focus == next
                ? const WpGlyph(Icons.check)
                : null,
            onTap: () {
              r.mode(next);
              Navigator.pop(context);
            },
          ),
        ListTile(
          leading: const WpGlyph(Icons.headphones),
          title: Text(context.words.settingsListen),
          autofocus: displayOf(context).couch && r.listening,
          trailing: r.listening ? const WpGlyph(Icons.check) : null,
          onTap: () {
            r.listen();
            Navigator.pop(context);
          },
        ),
      ],
    ),
  );
  Future<void> display(BuildContext context) {
    if (displayOf(context).mobile) return showThemes(context, session, r);
    if (!r.focus && displayOf(context).readerChrome) {
      return showReadingTray(
        context,
        PageDisplay(r),
        dress: (tray) => PageToned(r, child: tray),
      );
    }
    return sheet(context, context.words.settingsDisplay, DisplayOptions(r));
  }

  Future<void> themes(BuildContext context) {
    if (!r.focus) return display(context);
    r.pause();
    return showFocusAppearance(
      context,
      session.focusProfile,
      r.look,
      reader: r,
    );
  }

  void xray(BuildContext context) => openXray(context, session, book, r);
}
