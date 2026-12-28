import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/catalog.dart';
import '../data/reader_account.dart' show LinkedLibrary;
import '../data/vault.dart';
import '../data/wordperch_accounts.dart';
import '../domain/owner_place.dart';
import '../kit.dart';
import '../ui/top_row.dart';
import '../ui/wp_glyph.dart';
import 'adding/above.dart';
import 'adding/desk.dart';
import 'components.dart';
import 'connections/credentials.dart';
import 'finish_account.dart';
import 'first_library.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'linked_libraries.dart';
import 'notebook.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'page_top.dart';
import 'passkey_settings.dart';
import 'phone_chrome.dart';
import 'provider_sign_in.dart';
import 'reader_exit.dart';
import 'session_host.dart';
import 'setup_page.dart';

class EmptyLibrary extends StatefulWidget {
  const EmptyLibrary(this.access, this.reader, {super.key});
  final Access access;
  final ReaderIdentity reader;

  @override
  State<EmptyLibrary> createState() => _EmptyLibraryState();
}

class _EmptyLibraryState extends State<EmptyLibrary> {
  late final session = LibrarySession(widget.access, widget.reader);
  late final FirstLibrary _first;
  bool _entering = false;

  @override
  void initState() {
    super.initState();
    session
      ..addListener(_changed)
      ..openAddedBooks();
    session.adding?.addListener(_changed);
    _first = FirstLibrary(
      session.tvs,
      ask: Accounts(widget.access.api).me,
      busy: () => _sending || ModalRoute.isCurrentOf(context) == false,
      enter: _enter,
    );
  }

  bool get _sending =>
      widget.access.browser &&
      (session.adding?.arrivals.any((one) => one.unfinished) ?? false);

  void _changed() {
    final added = session.adding?.arrivals ?? const [];
    if (_sending || !added.any((one) => one.readable)) return;
    _enter();
  }

  void _enter([ReaderIdentity? reader]) {
    if (_entering) return;
    _entering = true;
    scheduleMicrotask(() {
      if (mounted) SessionHost.finish(context, reader);
    });
  }

  late final access = (
    session.account.libraries(),
    ReaderVault(widget.access.api, widget.reader.id).list(),
  ).wait;

  late final _refused = access.then(
    (found) => _expired(found.$1) || _stale(found.$2),
    onError: (_) => false,
  );

  static bool _expired(List<LinkedLibrary> members) =>
      members.any((row) => row.state == 'needs_relink');

  static bool _stale(VaultList primary) =>
      primary.acceptsKavita && primary.kavita != null;

  Future<void> choose() async {
    final linked = await showPage<bool>(
      context,
      LibraryAccounts(session, returnOnLink: true),
    );
    if (linked == true && mounted) SessionHost.finish(context);
  }

  Future<void> connect() async {
    final linked = await connectReaderLibrary(context, session);
    if (linked && mounted) SessionHost.finish(context);
  }

  Future<void> finish() async {
    final made = await finishAccount(context, widget.access.api, widget.reader);
    if (made && mounted) SessionHost.finish(context);
  }

  Future<void> continueSetup() async {
    await showPage<void>(
      context,
      SetupPage(
        widget.access,
        reading: true,
        done: (reader) => SessionHost.finish(context, reader),
        openAdmin: () => showPage<void>(
          context,
          OwnerPage(widget.access, reader: true),
          location: ReaderLocation.admin,
        ),
      ),
      location: ReaderLocation.setup,
    );
    if (mounted) SessionHost.finish(context);
  }

  @override
  void dispose() {
    _first.close();
    session.adding?.removeListener(_changed);
    session.removeListener(_changed);
    session.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    void reset() => SessionHost.finish(context);
    final edge = MediaQuery.paddingOf(context);
    return Center(
      child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          onPhone(context, UiEdge.page, 24),
          24 + edge.top,
          onPhone(context, UiEdge.page, 24),
          24 + edge.bottom,
        ),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 430),
          child: FutureBuilder(
            future: (session.admin, _refused).wait,
            builder: (context, snapshot) => ListenableBuilder(
              listenable: session.adding ?? session,
              builder: (context, _) {
                final adding = session.adding;
                final mayAdd = adding?.mayAdd ?? false;
                void enter(Object _) => reset();
                final desk = switch (adding) {
                  final queue? => AddingDesk(session, queue, enter, enter),
                  null => null,
                };
                final owner = snapshot.data?.$1 == true;
                final refused = snapshot.data?.$2 == true;
                final phone = phoneSetup(context, widget.access);
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    WpGlyph(
                      Icons.auto_stories_rounded,
                      color: tone.accent,
                      size: 48,
                    ),
                    gap(20),
                    text(
                      context.words.setupWelcomeName(widget.reader.name),
                      29,
                      bold: true,
                      tracking: -.6,
                      align: TextAlign.center,
                      phone: PhoneText.page,
                      heading: true,
                    ),
                    gap(12),
                    FutureBuilder(
                      future: access,
                      builder: (context, snapshot) {
                        final words = context.words;
                        final (members, primary) =
                            snapshot.data ?? (null, null);
                        final hasMembers = members?.isNotEmpty == true;
                        final expired = members != null && _expired(members);
                        final kavita = primary?.acceptsKavita == true;
                        final stale = primary != null && _stale(primary);
                        final detail = switch (snapshot.connectionState) {
                          ConnectionState.done when snapshot.hasError =>
                            words.accessLibraryError,
                          ConnectionState.done when expired || stale =>
                            words.accessLibraryExpired,
                          ConnectionState.done when owner && phone =>
                            words.setupPhoneContinueAbout,
                          ConnectionState.done when owner =>
                            words.accessReadyAddBooks,
                          ConnectionState.done when hasMembers || kavita =>
                            words.accessLibraryReady,
                          ConnectionState.done when mayAdd =>
                            words.accessReadyAddBooks,
                          ConnectionState.done => words.accessLibraryMissing,
                          _ => '',
                        };
                        return Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            text(
                              detail,
                              17,
                              color: tone.secondary,
                              align: TextAlign.center,
                            ),
                            gap(30),
                            if (hasMembers) ...[
                              action(
                                expired
                                    ? words.accessLibraryReconnect
                                    : words.accessLibraryConnect,
                                Icons.library_books_outlined,
                                choose,
                                primary: !owner || expired,
                              ),
                              gap(12),
                            ],
                            if (kavita) ...[
                              action(
                                stale
                                    ? words.kavitaReconnect
                                    : words.kavitaConnect,
                                Icons.link,
                                connect,
                                primary: stale && !expired,
                              ),
                              gap(12),
                            ],
                          ],
                        );
                      },
                    ),
                    if (desk != null && adding!.cards.isNotEmpty) ...[
                      ArrivalsAbove(desk, adding.cards),
                      gap(20),
                    ],
                    if (desk != null && mayAdd) ...[
                      action(
                        context.words.libraryAddBooks,
                        Icons.add,
                        () => desk.add(context),
                        primary: !refused && !(owner && phone),
                      ),
                      gap(12),
                    ],
                    if (widget.reader.finishAccount) ...[
                      action(
                        context.words.finishAccountTitle,
                        Icons.person_add_alt_1_outlined,
                        () => unawaited(finish()),
                        primary: true,
                      ),
                      gap(12),
                    ],
                    if (owner && phone && !refused) ...[
                      action(
                        context.words.setupContinueSetup,
                        Icons.arrow_forward_rounded,
                        continueSetup,
                        primary: true,
                      ),
                      gap(12),
                    ],
                    if (owner) ...[
                      action(
                        refused
                            ? context.words.libraryYourLibraries
                            : mayAdd
                            ? context.words.setupConnectLibraryTitle
                            : context.words.libraryAddBooks,
                        refused || mayAdd
                            ? Icons.library_books_outlined
                            : Icons.add,
                        () => showPage<void>(
                          context,
                          OwnerPage(
                            widget.access,
                            reader: true,
                            initial: OwnerPlace.libraries.path,
                          ),
                          location: ReaderLocation.admin,
                        ),
                        primary: !phone && !mayAdd && !refused,
                      ),
                      gap(12),
                    ],
                    action(
                      context.words.libraryOpenNotebook,
                      Icons.edit_note_rounded,
                      () => showPage<void>(
                        context,
                        phone
                            ? _OwnNotebook(session)
                            : Scaffold(
                                appBar: AppBar(
                                  title: Builder(
                                    builder: (context) =>
                                        Text(context.words.webTitleNotebook),
                                  ),
                                ),
                                body: SafeArea(child: NotebookPage(session)),
                              ),
                      ),
                      primary: !owner && !mayAdd && !refused,
                    ),
                    gap(12),
                    TextButton(
                      onPressed: reset,
                      child: Text(context.words.libraryCheckAccess),
                    ),
                    if (widget.access.browser) ProviderSignIn(widget.access),
                    if (WordPerchAccounts(widget.access.api).passkeys)
                      TextButton(
                        onPressed: () =>
                            PasskeySettings.open(context, widget.access.api),
                        child: Text(context.words.phonePasskeys),
                      ),
                    const Divider(),
                    TextButton(
                      onPressed: () => signOutReader(context, session, reset),
                      child: Text(context.words.settingsSignOut),
                    ),
                    TextButton(
                      onPressed: () => signOutReader(
                        context,
                        session,
                        reset,
                        everywhere: true,
                      ),
                      child: Text(context.words.phoneSignOutEverywhere),
                    ),
                  ],
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}

class _OwnNotebook extends StatelessWidget {
  const _OwnNotebook(this.session);
  final LibrarySession session;

  @override
  Widget build(BuildContext context) {
    final edge = MediaQuery.paddingOf(context);
    return Scaffold(
      body: SafeArea(
        bottom: false,
        child: PhoneChrome(
          button: null,
          clearance: edge.bottom,
          status: edge.top,
          child: PageTop(
            heading: Padding(
              padding: const EdgeInsets.symmetric(vertical: 6),
              child: TopRow(
                context.words.appTabNotes,
                landscape: displayOf(context).short,
                gap: 12,
                leading: GlassSurface(
                  child: circle(
                    context.words.commonBack,
                    Icons.arrow_back_ios_new,
                    () => Navigator.maybePop(context),
                    flat: true,
                  ),
                ),
              ),
            ),
            child: NotebookPage(session),
          ),
        ),
      ),
    );
  }
}
