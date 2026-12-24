import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/notebook/page_writer.dart';
import '../../../data/notes.dart';
import '../../../domain/note_facts.dart' show readingCopy;
import '../../../domain/notebook/note_page.dart';
import '../../../domain/notebook/whole_book.dart';
import '../../../domain/notebook_visuals/note_source.dart';
import '../../../kit.dart';
import '../../../ui/clear_top.dart';
import '../../../ui/haptics.dart';
import '../../../ui/notebook/visuals/finished_book_body.dart';
import '../../components.dart';
import '../../composer/book_tint.dart';
import '../../i18n/language.dart';
import '../doors.dart';
import '../light.dart';
import '../rows.dart';
import '../visual_words.dart';
import '../whole_making.dart';
import 'look.dart';
import 'sheet.dart';
import 'talk.dart';

class NotePageDoor extends StatelessWidget {
  const NotePageDoor(
    this.writer, {
    required this.whole,
    required this.page,
    super.key,
  });
  final PageWriter writer;
  final WidgetBuilder whole, page;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: writer,
    builder: (context, _) => switch (writer.page) {
      final now? when WholeBook.fits(now) => whole(context),
      _ => page(context),
    },
  );
}

class WholeBookView extends StatefulWidget {
  const WholeBookView(
    this.doors,
    this.writer, {
    required this.edit,
    required this.open,
    super.key,
  });
  final NotesDoors doors;
  final PageWriter writer;
  final VoidCallback edit;
  final ValueChanged<String> open;

  @override
  State<WholeBookView> createState() => _WholeBookViewState();
}

class _WholeBookViewState extends State<WholeBookView> {
  late final making = WholeMaking(widget.doors.session, about);
  NotePage? _read;
  late WholeBook _whole;
  bool _calling = false;

  PageWriter get writer => widget.writer;
  NotePage get page => writer.page!;
  String get about => page.card.book ?? '';

  WholeBook get whole {
    final now = page;
    if (!identical(_read, now)) {
      _read = now;
      _whole = WholeBook(now);
    }
    return _whole;
  }

  @override
  void initState() {
    super.initState();
    widget.doors.live?.getReady();
    unawaited(making.look());
  }

  @override
  void dispose() {
    widget.doors.live?.note.leave(writer.id);
    making.dispose();
    super.dispose();
  }

  void _turnNote() {
    if (!mounted || ModalRoute.of(context)?.isCurrent == false) return;
    widget.doors.live?.note
      ?..settled = null
      ..turn((page: writer.id, block: null));
  }

  Future<void> _talk() async {
    final live = widget.doors.live;
    if (live == null || _calling) return;
    Haptics.press();
    if (live.active) return live.expand();
    _calling = true;
    try {
      final book = await widget.doors.book(about);
      if (!mounted) return;
      _turnNote();
      live.startOnPage(context, book);
    } finally {
      _calling = false;
    }
  }

  Future<void> _ask() async {
    final words = context.words.pagesTalkAbout(page.title);
    final book = await widget.doors.book(about);
    if (book != null) widget.doors.ask?.call(book, words);
  }

  Future<void> _again() async {
    final failed = context.words.pagesWholeFailed;
    final made = await making.make();
    if (!made && mounted) toast(context, making.trouble ?? failed);
  }

  Future<void> _from(List<NoteSource> sources) async {
    final one = sources.length == 1
        ? sources.single
        : await showNotesSheet<NoteSource>(
            context,
            (_) => _Sources(widget.doors, about, whole, sources),
          );
    final origin = one == null ? null : whole.origin(one);
    if (origin == null || !mounted) return;
    switch (origin) {
      case {'kind': 'page', 'id': final String id}:
        widget.open(id);
      case {'href': final String href} when href.isNotEmpty:
        final book = origin['book'] as String? ?? about;
        final opened = await widget.doors.passage(book, href, null);
        if (!opened && mounted) toast(context, context.words.pagesPassageAway);
      case {'kind': 'message', 'thread': final String thread}:
        widget.doors.chat?.call(thread);
      case {'id': final String id}:
        await Navigator.of(context).maybePop();
        widget.doors.note?.call(id);
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([writer, making]),
    builder: (context, _) => BookTint(
      widget.doors.session,
      page.card.book,
      (context, tint) => _page(context, PageLook.of(context, tint)),
    ),
  );

  Widget _page(BuildContext context, PageLook look) {
    final w = context.words;
    final edge = MediaQuery.paddingOf(context);
    final live = widget.doors.live;
    WidgetsBinding.instance.addPostFrameCallback((_) => _turnNote());
    return Scaffold(
      backgroundColor: look.tone.navigationCanvas,
      body: Stack(
        fit: StackFit.expand,
        children: [
          NotesLight(widget.doors.session, page.card.book, strength: .5),
          ClearTop(
            clock: edge.top,
            child: CustomScrollView(
              physics: const AlwaysScrollableScrollPhysics(
                parent: BouncingScrollPhysics(),
              ),
              slivers: [
                SliverToBoxAdapter(
                  child: Padding(
                    padding: EdgeInsets.fromLTRB(
                      UiEdge.page,
                      edge.top + 74,
                      UiEdge.page,
                      0,
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Semantics(
                          header: true,
                          child: Text(page.title, style: look.titlePen.style),
                        ),
                        gap(20),
                        NotesPills(
                          write: widget.edit,
                          writeLabel: w.pagesWholeEdit,
                          talkLabel: w.pagesTalk,
                          talk: widget.doors.ask == null
                              ? null
                              : () => unawaited(_ask()),
                        ),
                        gap(32),
                      ],
                    ),
                  ),
                ),
                FinishedBookBody(
                  book: whole.book,
                  tint: look.tint,
                  copy: ReaderNotebookCopy(w),
                  open: (sources) => unawaited(_from(sources)),
                ),
                if (making.running || making.offered)
                  SliverToBoxAdapter(
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(
                        UiEdge.page,
                        34,
                        UiEdge.page,
                        0,
                      ),
                      child: WholeRow(
                        making,
                        name: w.pagesWholeAgain,
                        detail: w.pagesWholeAgainAbout,
                        run: () => unawaited(_again()),
                      ),
                    ),
                  ),
                SliverToBoxAdapter(
                  child: SizedBox(height: PageTalk.orbRoom(context) + 40),
                ),
              ],
            ),
          ),
          Positioned(
            top: edge.top + 8,
            left: 16,
            child: GlassSurface(
              overArtwork: true,
              child: circle(
                w.commonBack,
                Icons.chevron_left,
                () => Navigator.of(context).maybePop(),
                flat: true,
              ),
            ),
          ),
          if (live != null && live.reachable)
            PageTalk(
              live,
              tap: () => unawaited(_talk()),
              keys: 0,
              safe: edge.bottom,
              typing: false,
              tools: false,
              chosen: false,
            ),
        ],
      ),
    );
  }
}

class WholeRow extends StatelessWidget {
  const WholeRow(
    this.making, {
    required this.name,
    required this.run,
    this.detail,
    super.key,
  });
  final WholeMaking making;
  final String name;
  final String? detail;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => making.running
      ? Semantics(
          liveRegion: true,
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 13),
            child: Row(
              spacing: 14,
              children: [
                const SizedBox.square(
                  dimension: 22,
                  child: CircularProgressIndicator.adaptive(strokeWidth: 2),
                ),
                Expanded(child: text(context.words.pagesWholeMaking, 16.5)),
              ],
            ),
          ),
        )
      : NotesRow(
          name: name,
          detail: detail,
          icon: Icons.auto_stories_outlined,
          run: run,
        );
}

class _Sources extends StatefulWidget {
  const _Sources(this.doors, this.book, this.whole, this.sources);
  final NotesDoors doors;
  final String book;
  final WholeBook whole;
  final List<NoteSource> sources;

  @override
  State<_Sources> createState() => _SourcesState();
}

class _SourcesState extends State<_Sources> {
  Map<String, Annotation> notes = const {};

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    try {
      final all = await widget.doors.session.notes.all(widget.book);
      if (mounted) setState(() => notes = {for (final n in all) n.id: n});
    } on ApiFailure catch (_) {}
  }

  String? _words(NoteSource source) {
    final note = notes[widget.whole.origin(source)?['id']];
    if (note == null) return null;
    final said = readingCopy(note.body).trim();
    final words = said.isEmpty ? note.quote.trim() : said;
    return words.isEmpty ? null : words;
  }

  @override
  Widget build(BuildContext context) {
    final copy = ReaderNotebookCopy(context.words);
    return NotesSheet(
      title: context.words.pagesWholeSources,
      slivers: [
        SliverPadding(
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          sliver: SliverList.builder(
            itemCount: widget.sources.length,
            itemBuilder: (context, i) {
              final source = widget.sources[i];
              final words = _words(source);
              return NotesRow(
                name: words ?? copy.source(source),
                detail: words == null ? null : copy.source(source),
                icon: switch (source.origin) {
                  NoteOrigin.highlighted ||
                  NoteOrigin.book => Icons.menu_book_outlined,
                  NoteOrigin.asked => Icons.chat_bubble_outline,
                  NoteOrigin.said || NoteOrigin.wrote => Icons.edit_outlined,
                },
                run: () => Navigator.of(context).pop(source),
              );
            },
          ),
        ),
      ],
    );
  }
}
