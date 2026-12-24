import 'package:material_ui/material_ui.dart';

import '../data/discovery.dart';
import '../domain/home_shape.dart';
import '../domain/owner_place.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/wp_glyph.dart';
import 'components.dart' show ReaderLocation, showPage;
import 'device_style.dart';
import 'home_outline.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'linked_libraries.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'phone_chrome.dart';

class PhoneHomeTitle extends StatelessWidget {
  const PhoneHomeTitle({super.key});

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        d.short ? d.side.clamp(20, 58) : 20,
        d.short ? 0 : 6,
        18,
        d.short ? 0 : 3,
      ),
      child: Row(
        spacing: 8,
        children: [
          Expanded(
            child: ConstrainedBox(
              constraints: BoxConstraints(minHeight: d.short ? 0 : 44),
              child: Align(
                alignment: Alignment.centerLeft,
                heightFactor: 1,
                child: Semantics(
                  header: true,
                  child: PhoneTitle(
                    context.words.appTabHome,
                    landscape: d.short,
                  ),
                ),
              ),
            ),
          ),
          ?PhoneChrome.homeActionsOf(context),
        ],
      ),
    );
  }
}

class HomeStatus extends StatelessWidget {
  const HomeStatus(
    this.session, {
    this.home,
    this.failed = false,
    this.reconnect = false,
    super.key,
  });

  final LibrarySession session;
  final Discovery? home;
  final bool failed, reconnect;

  @override
  Widget build(BuildContext context) {
    if (home == null && !failed && HomeOutline.fits(context)) {
      return HomeOutline(
        StyleScope.of(context)?.settings.homeShape ?? const HomeShape(),
      );
    }
    return _notice(context);
  }

  Widget _notice(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (displayOf(context).mobile) const PhoneHomeTitle(),
      Expanded(
        child: Center(
          child: SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              28,
              22,
              28,
              60 + PhoneChrome.clearanceOf(context),
            ),
            child: home == null && !failed
                ? const CircularProgressIndicator.adaptive()
                : LibraryNotice(
                    session,
                    home: home,
                    failed: failed,
                    reconnect: reconnect,
                  ),
          ),
        ),
      ),
    ],
  );
}

class LibraryNotice extends StatelessWidget {
  const LibraryNotice(
    this.session, {
    this.home,
    this.failed = false,
    this.reconnect = false,
    super.key,
  });

  final LibrarySession session;
  final Discovery? home;
  final bool failed, reconnect;

  bool get _bare => switch (home) {
    _ when failed || reconnect => false,
    Discovery(:final noLibrary, :final offline) => !noLibrary && !offline,
    null => true,
  };

  @override
  Widget build(BuildContext context) => FutureBuilder<bool>(
    future: _bare ? session.admin : null,
    builder: (context, admin) => _message(context, admin.data == true),
  );

  Widget _message(BuildContext context, bool admin) {
    final d = displayOf(context);
    final tv = d.couch;
    final wide = tv || d.tabletTools || d.wideBrowser;
    final w = context.words;
    final tone = Tones.of(context);
    final (icon, title, detail) = switch (home) {
      _ when reconnect => (
        Icons.link_off,
        'Reconnect your library',
        tv
            ? 'Update your library connection on your phone, then try again.'
            : 'You’re still signed in to WordPerch. Update your library key to see your books again.',
      ),
      _ when failed => (
        Icons.wifi_off,
        w.libraryHomeCantReach,
        w.libraryHomeCheckConnection,
      ),
      Discovery(noLibrary: true) => (
        Icons.lock_outline,
        w.accessNoLibrary,
        w.accessAskOwner,
      ),
      Discovery(offline: true) => (
        Icons.cloud_off,
        w.clientLibraryOffline,
        w.libraryHomeOfflineNote,
      ),
      _ => (
        Icons.library_books_outlined,
        w.libraryNoBooks,
        admin ? w.libraryAddBooksNote : w.accessNoBooks,
      ),
    };
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxWidth: tv
            ? 740
            : wide
            ? 460
            : 330,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          ExcludeSemantics(
            child: WpGlyph(
              icon,
              color: tone.secondary,
              size: tv
                  ? 82
                  : wide
                  ? 58
                  : 48,
            ),
          ),
          gap(tv ? 26 : 16),
          Semantics(
            header: true,
            liveRegion: true,
            child: text(
              title,
              tv
                  ? 44
                  : wide
                  ? 30
                  : 23,
              weight: FontWeight.w700,
              tracking: -.55,
              align: TextAlign.center,
            ),
          ),
          gap(6),
          text(
            detail,
            tv
                ? 28
                : wide
                ? 19
                : 16,
            color: muted,
            align: TextAlign.center,
            height: 1.32,
          ),
          gap(wide ? 24 : 16),
          if (reconnect && !tv && !session.api.isDisplay) ...[
            action(
              'Your libraries',
              Icons.link,
              () => showPage<void>(context, LibraryAccounts(session)),
              primary: true,
            ),
            gap(12),
          ],
          if (admin) ...[
            action(w.libraryAddBooks, Icons.add, () async {
              await showPage<void>(
                context,
                OwnerPage(
                  session.access,
                  reader: true,
                  initial: OwnerPlace.libraries.path,
                ),
                location: ReaderLocation.admin,
              );
              session.refresh();
            }, primary: true),
            gap(12),
          ],
          GlassSurface(
            child: Padding(
              padding: EdgeInsets.symmetric(horizontal: tv ? 24 : 14),
              child: action(
                failed ? w.commonTryAgain : w.libraryCheckAgain,
                null,
                session.refresh,
                flat: true,
                tint: tv ? tone.ink : tone.accent,
                tv: tv,
                first: tv,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
