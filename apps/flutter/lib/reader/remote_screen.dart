import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/remote.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'asking_page.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'reading_page.dart';
import 'study/phone_page.dart';

void showRemote(
  BuildContext context,
  LibrarySession session,
  String id,
  String name,
) {
  unawaited(
    showPage<void>(
      context,
      RemoteScreen(session, id, name),
      location: ReaderLocation(['remote', id], 'Remote'),
    ),
  );
}

class RemoteScreen extends StatefulWidget {
  const RemoteScreen(this.session, this.id, this.name, {super.key});
  final LibrarySession session;
  final String id, name;
  @override
  State<RemoteScreen> createState() => _RemoteScreen();
}

class _RemoteScreen extends State<RemoteScreen> {
  late final remote = RemoteControl(widget.session.api);
  RemoteNow? now, writing;
  Timer? timer;
  String? error;
  bool busy = false;
  final note = TextEditingController();

  @override
  void initState() {
    super.initState();
    unawaited(poll());
  }

  @override
  void dispose() {
    timer?.cancel();
    note.dispose();
    super.dispose();
  }

  Future<void> poll() async {
    timer?.cancel();
    try {
      final value = await remote.now(widget.id);
      if (mounted) {
        setState(() {
          now = value;
          error = null;
        });
      }
    } on Object catch (e) {
      if (mounted) setState(() => error = humanError(e));
    }
    if (mounted) timer = Timer(const Duration(seconds: 2), poll);
  }

  Future<void> command(String action) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await remote.command(widget.id, action);
      if (!mounted) return;
      if (now != null && (action == 'pause' || action == 'play')) {
        now = RemoteNow({...now!.data, 'playing': action == 'play'});
      }
    } on Object catch (e) {
      if (mounted) {
        toast(
          context,
          e is ApiFailure && e.code == 'display_not_reading'
              ? "${widget.name} isn't reading right now."
              : humanError(e),
        );
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> save() async {
    if (busy || writing == null || note.text.trim().isEmpty) return;
    setState(() => busy = true);
    try {
      final notes = widget.session.notes;
      final saved = await writing!.note(notes, note.text);
      if (!mounted) return;
      writing = null;
      note.clear();
      toast(
        context,
        notes.queue?.contains(saved.id) == true
            ? context.words.readerNoteSavedOnDevice
            : context.words.tvRemoteNoteSaved,
      );
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> read(CatalogBook book) async {
    CatalogBook? next = book;
    while (mounted && next != null) {
      next = await showPage<CatalogBook>(
        context,
        ReadingPage(widget.session, next, null),
        location: ReaderLocation(['reader', next.id], next.title),
      );
    }
    widget.session.refresh();
  }

  @override
  Widget build(BuildContext context) {
    final state = now;
    final d = displayOf(context);
    final immersive =
        !d.short && d.readerChrome && state != null && state.reading;
    Widget control(String label, IconData icon, String name) => immersive
        ? GlassSurface(
            child: IconButton(
              tooltip: label,
              icon: WpGlyph(icon),
              iconSize: 32,
              constraints: const BoxConstraints.tightFor(width: 64, height: 64),
              onPressed: busy || error != null ? null : () => command(name),
            ),
          )
        : Semantics(
            label: label,
            button: true,
            enabled: !busy && error == null,
            child: IconButton.filledTonal(
              icon: WpGlyph(icon),
              iconSize: 32,
              constraints: const BoxConstraints.tightFor(width: 64, height: 64),
              onPressed: busy || error != null ? null : () => command(name),
            ),
          );
    Widget body(BuildContext context) => state == null
        ? error == null
              ? const Center(child: CircularProgressIndicator.adaptive())
              : Notice(error!, retry: poll)
        : Align(
            alignment: Alignment.topCenter,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 680),
              child: ListView(
                padding: flowInsets(
                  context,
                  EdgeInsets.fromLTRB(
                    onPhone(context, UiEdge.page, 22),
                    18,
                    onPhone(context, UiEdge.page, 22),
                    90,
                  ),
                ),
                children: [
                  if (immersive)
                    Center(
                      child: ExcludeSemantics(
                        child: BookCover(widget.session, state.book, 96),
                      ),
                    ),
                  if (immersive) gap(18),
                  text(
                    error ?? state.label,
                    16,
                    color: muted,
                    align: immersive ? TextAlign.center : null,
                    phone: PhoneText.second,
                  ),
                  if (state.reading) ...[
                    gap(14),
                    text(
                      state.book.title,
                      32,
                      book: !displayOf(context).mobile,
                      weight: displayOf(context).mobile
                          ? FontWeight.w700
                          : FontWeight.w400,
                      align: immersive ? TextAlign.center : null,
                      phone: PhoneText.title,
                    ),
                    if (state.chapter case final chapter?)
                      text(
                        chapter,
                        18,
                        color: muted,
                        align: immersive ? TextAlign.center : null,
                        phone: PhoneText.body,
                      ),
                    if (state.passage case final passage?) ...[
                      gap(18),
                      DecoratedBox(
                        decoration: pane(
                          fill: Tones.of(context).surface(context),
                          radius: onPhone(context, UiCorner.card, 22),
                        ),
                        child: Padding(
                          padding: const EdgeInsets.all(20),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              text(
                                context.words.tvRemoteOnTvNow,
                                13,
                                color: muted,
                              ),
                              gap(8),
                              text(
                                passage,
                                20,
                                book: true,
                                lines: 8,
                                height: 1.5,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ],
                    gap(16),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: state.mode == 'pages'
                          ? [
                              control(
                                context.words.tvRemotePreviousPage,
                                Icons.chevron_left,
                                'previous',
                              ),
                              gap(28),
                              control(
                                context.words.tvRemoteNextPage,
                                Icons.chevron_right,
                                'next',
                              ),
                            ]
                          : [
                              state.playing
                                  ? control(
                                      context.words.readerPlaybackPause,
                                      Icons.pause,
                                      'pause',
                                    )
                                  : control(
                                      context.words.settingsPlay,
                                      Icons.play_arrow,
                                      'play',
                                    ),
                            ],
                    ),
                    gap(20),
                    Wrap(
                      alignment: immersive
                          ? WrapAlignment.center
                          : WrapAlignment.start,
                      spacing: 12,
                      runSpacing: 8,
                      children: [
                        if (widget.session.reader.canAsk)
                          action(
                            context.words.tvRemoteAsk,
                            Icons.auto_awesome_outlined,
                            () => showPage<void>(
                              context,
                              askingPage(
                                context,
                                widget.session,
                                context.words.appTabAsk,
                                book: state.book,
                              ),
                            ),
                          ),
                        TextButton.icon(
                          onPressed: state.anchored && !busy
                              ? () => setState(() {
                                  writing = writing == null ? state : null;
                                  note.clear();
                                })
                              : null,
                          icon: const WpGlyph(Icons.edit_note),
                          label: Text(context.words.tvRemoteSaveNote),
                        ),
                      ],
                    ),
                  ],
                  if (writing case final anchor?) ...[
                    gap(16),
                    if (anchor.passage != state.passage)
                      text(
                        anchor.passage!,
                        16,
                        book: true,
                        lines: 4,
                        phone: PhoneText.body,
                      ),
                    gap(14),
                    TextField(
                      key: const ValueKey('remote-note'),
                      controller: note,
                      minLines: 3,
                      maxLines: 4,
                      autofocus: true,
                      decoration: InputDecoration(
                        labelText: context.words.tvRemoteNoteHint,
                      ),
                      onChanged: (_) => setState(() {}),
                    ),
                    gap(12),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: FilledButton(
                        onPressed: busy || note.text.trim().isEmpty
                            ? null
                            : save,
                        child: Text(context.words.readerSaveNote),
                      ),
                    ),
                    gap(8),
                    text(context.words.tvRemoteNotePinned, 13, color: muted),
                  ],
                  if (state.reading) ...[
                    gap(22),
                    Align(
                      alignment: immersive
                          ? Alignment.center
                          : Alignment.centerLeft,
                      child: action(
                        d.mobile
                            ? context.words.tvRemoteReadOnPhone
                            : d.name == 'web'
                            ? context.words.tvRemoteReadOnDevice
                            : context.words.tvRemoteReadOnTablet,
                        Icons.menu_book_outlined,
                        () => read(state.book),
                        primary: true,
                      ),
                    ),
                    gap(8),
                    text(
                      context.words.tvRemotePicksUp,
                      14,
                      color: muted,
                      align: immersive ? TextAlign.center : null,
                      phone: PhoneText.second,
                    ),
                  ],
                ],
              ),
            ),
          );
    return immersive
        ? studyPage(
            context,
            widget.session,
            state.book,
            state.name,
            Builder(builder: body),
          )
        : Subpage.flowing(state?.name ?? widget.name, body);
  }
}
