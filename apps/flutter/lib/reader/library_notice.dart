import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api/models.g.dart' show Arriving;
import '../data/arrival.dart';
import '../data/discovery.dart';
import '../domain/home_shape.dart';
import '../domain/owner_place.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/couch/button.dart';
import '../ui/top_row.dart';
import '../ui/wp_glyph.dart';
import 'components.dart' show Notice, ReaderLocation, showPage;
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
      child: TopRow(
        context.words.appTabHome,
        landscape: d.short,
        trailing: PhoneChrome.homeActionsOf(context),
      ),
    );
  }
}

String arrivingTitle(ReaderStrings w, Arrival arriving) =>
    switch ((arriving.state, arriving.from)) {
      (Arriving.loading, [final one]) => w.libraryLoadingFrom(one),
      (Arriving.loading, _) => w.libraryLoadingBooks,
      (Arriving.slow, []) when arriving.silentForAWhile => w.librarySilent,
      (Arriving.slow, [final one]) when arriving.silentForAWhile =>
        w.librarySilentOne(one),
      (Arriving.slow, [final one, final two]) when arriving.silentForAWhile =>
        w.librarySilentTwo(one, two),
      (Arriving.slow, _) when arriving.silentForAWhile => w.librarySilentSome,
      (Arriving.slow, []) => w.librarySlow,
      (Arriving.slow, [final one]) => w.librarySlowOne(one),
      (Arriving.slow, [final one, final two]) => w.librarySlowTwo(one, two),
      (Arriving.slow, _) => w.librarySlowSome,
      (Arriving.failed, []) => w.libraryBooksFailed,
      (Arriving.failed, [final one]) => w.libraryFailedFrom(one),
      (Arriving.failed, _) => w.libraryFailedSome,
    };

String arrivingNote(ReaderStrings w, Arrival arriving) =>
    switch (arriving.state) {
      Arriving.loading => w.libraryLoadingBooksNote,
      Arriving.slow when arriving.from.length > 1 => w.librarySlowSomeNote,
      Arriving.slow => w.librarySlowNote,
      Arriving.failed => w.libraryBooksFailedNote,
    };

class NoBooks extends StatelessWidget {
  const NoBooks(this.session, {super.key});
  final LibrarySession session;

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: session.home,
    builder: (context, home) {
      final w = context.words;
      final arriving = home.data?.arriving;
      return Notice(
        arriving == null ? w.notesNoBooks : arrivingTitle(w, arriving),
      );
    },
  );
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
              (displayOf(context).short ? 16 : 60) +
                  PhoneChrome.clearanceOf(context),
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

Future<void> openOwnerLibraries(BuildContext context, LibrarySession session) =>
    _openOwner(context, session, OwnerPlace.libraries);

Future<void> openOwnerPlugins(BuildContext context, LibrarySession session) =>
    _openOwner(context, session, OwnerPlace.plugins);

Future<void> openOwnerVideo(BuildContext context, LibrarySession session) =>
    _openOwner(context, session, OwnerPlace.video);

Future<void> _openOwner(
  BuildContext context,
  LibrarySession session,
  OwnerPlace place,
) async {
  await showPage<void>(
    context,
    OwnerPage(session.access, reader: true, initial: place.path),
    location: ReaderLocation.admin,
  );
  session.refresh();
}

class LibraryNotice extends StatelessWidget {
  const LibraryNotice(
    this.session, {
    this.home,
    this.failed = false,
    this.reconnect = false,
    this.patient = false,
    Arrival? arriving,
    super.key,
  }) : _arriving = arriving;

  final LibrarySession session;
  final Discovery? home;
  final bool failed, reconnect, patient;
  final Arrival? _arriving;

  Arrival? get arriving => switch (_arriving ?? home?.arriving) {
    _? when session.asking => Arrival.loading,
    final found => found,
  };

  bool get _bare => switch (home) {
    _ when failed || reconnect || arriving != null => false,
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
    final loading = !failed && !reconnect && (arriving?.isLoading ?? false);
    final (icon, title, detail) = switch (home) {
      _ when reconnect => (
        Icons.link_off,
        w.libraryReconnect,
        tv ? w.libraryReconnectNoteTv : w.libraryReconnectNote,
      ),
      _ when failed => (
        Icons.wifi_off,
        w.libraryHomeCantReach,
        w.libraryHomeCheckConnection,
      ),
      _ when arriving != null => (
        Icons.library_books_outlined,
        arrivingTitle(w, arriving!),
        arrivingNote(w, arriving!),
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
    final words = [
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
          phone: PhoneText.heading,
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
        phone: PhoneText.second,
      ),
    ];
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
          if (loading)
            const CircularProgressIndicator.adaptive()
          else if (!d.short)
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
          if (loading || !d.short) gap(tv ? 26 : 16),
          if (patient)
            LateWords(Column(mainAxisSize: MainAxisSize.min, children: words))
          else
            ...words,
          if (!loading) gap(wide ? 24 : 16),
          if (reconnect && !tv && !session.api.isDisplay) ...[
            action(
              w.libraryYourLibraries,
              Icons.link,
              () => showPage<void>(context, LibraryAccounts(session)),
              primary: true,
            ),
            gap(12),
          ],
          if (admin) ...[
            action(
              w.libraryAddBooks,
              Icons.add,
              () => openOwnerLibraries(context, session),
              primary: true,
            ),
            gap(12),
          ],
          if (!loading && tv)
            CouchButton(
              failed || arriving != null
                  ? w.commonTryAgain
                  : w.libraryCheckAgain,
              null,
              session.refresh,
              first: true,
            )
          else if (!loading)
            GlassSurface(
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 14),
                child: action(
                  failed || arriving != null
                      ? w.commonTryAgain
                      : w.libraryCheckAgain,
                  null,
                  session.refresh,
                  flat: true,
                  tint: tone.accent,
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class LateWords extends StatefulWidget {
  const LateWords(this.child, {super.key});
  final Widget child;

  static const wait = Duration(seconds: 2);

  @override
  State<LateWords> createState() => _LateWords();
}

class _LateWords extends State<LateWords> {
  late final Timer _timer;
  bool _late = false;

  @override
  void initState() {
    super.initState();
    _timer = Timer(LateWords.wait, () => setState(() => _late = true));
  }

  @override
  void dispose() {
    _timer.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedOpacity(
    opacity: _late ? 1 : 0,
    duration: MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 250),
    child: widget.child,
  );
}
