import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/clear_top.dart';
import '../../../ui/haptics.dart';
import '../../../ui/spoken_turn.dart';
import '../../../ui/unbroken.dart';
import '../../composer/book_tint.dart';
import '../../i18n/language.dart';
import '../../live/talk.dart';
import '../../wide/beside.dart';
import '../../wide/column.dart';
import '../../wide/nested.dart';
import '../doors.dart';
import '../light.dart';
import 'look.dart';
import 'talk.dart';

typedef FrameSlivers =
    List<Widget> Function(
      BuildContext context,
      PageLook look,
      VoidCallback? talk,
    );

class PageFrame extends StatefulWidget {
  const PageFrame(
    this.doors, {
    required this.title,
    required this.slivers,
    this.book,
    this.note,
    super.key,
  });
  final NotesDoors doors;
  final String title;
  final String? book, note;
  final FrameSlivers slivers;

  @override
  State<PageFrame> createState() => _PageFrameState();
}

class _PageFrameState extends State<PageFrame> {
  bool _calling = false;

  LiveTalk? get live => widget.doors.live;

  @override
  void initState() {
    super.initState();
    live?.getReady();
  }

  @override
  void dispose() {
    if (widget.note case final note?) live?.note.leave(note);
    super.dispose();
  }

  void _turnNote() {
    if (!mounted || ModalRoute.of(context)?.isCurrent == false) return;
    final note = widget.note;
    live?.note
      ?..settled = null
      ..turn(note == null ? null : (page: note, block: null));
  }

  Future<void> _talk() async {
    final live = this.live;
    if (live == null || _calling) return;
    Haptics.press();
    if (live.active) return live.expand();
    _calling = true;
    try {
      final about = widget.book;
      final book = about == null ? null : await widget.doors.book(about);
      if (!mounted) return;
      _turnNote();
      live.startOnPage(context, book);
    } finally {
      _calling = false;
    }
  }

  @override
  Widget build(BuildContext context) => BookTint(
    widget.doors.session,
    widget.book,
    (context, tint) => _page(context, PageLook.of(context, tint)),
  );

  static bool _framed(BuildContext context) =>
      BesideList.of(context) == null && WideBody.of(context) != null;

  static List<Widget> _column(BuildContext context, List<Widget> slivers) =>
      _framed(context) ? WideColumn.slivers(context, slivers) : slivers;

  Widget _page(BuildContext context, PageLook look) {
    final edge = MediaQuery.paddingOf(context);
    final live = this.live;
    final voice = live != null && live.reachable;
    WidgetsBinding.instance.addPostFrameCallback((_) => _turnNote());
    return Scaffold(
      backgroundColor: look.tone.navigationCanvas,
      body: Stack(
        fit: StackFit.expand,
        clipBehavior: Clip.none,
        children: [
          NotesLight(widget.doors.session, widget.book, strength: .5),
          SafeArea(
            top: false,
            bottom: false,
            child: Stack(
              fit: StackFit.expand,
              children: [
                SpokenTurn(
                  1,
                  child: ClearTop(
                    clock: edge.top,
                    child: CustomScrollView(
                      physics: const AlwaysScrollableScrollPhysics(
                        parent: BouncingScrollPhysics(),
                      ),
                      slivers: _column(context, [
                        SliverPadding(
                          padding: EdgeInsets.fromLTRB(
                            UiEdge.page,
                            edge.top + 74,
                            UiEdge.page,
                            0,
                          ),
                          sliver: SliverToBoxAdapter(
                            child: Semantics(
                              header: true,
                              child: Unbroken.of(
                                context,
                                Text(widget.title, style: look.titlePen.style),
                              ),
                            ),
                          ),
                        ),
                        ...widget.slivers(
                          context,
                          look,
                          voice ? () => unawaited(_talk()) : null,
                        ),
                        SliverToBoxAdapter(
                          child: SizedBox(
                            height: PageTalk.orbRoom(context) + 40,
                          ),
                        ),
                      ]),
                    ),
                  ),
                ),
                Positioned(
                  top: edge.top + 8,
                  left: _framed(context) ? WideColumn.side(context) : 16,
                  child: SpokenTurn(
                    0,
                    child: GlassSurface(
                      overArtwork: true,
                      child: circle(
                        context.words.commonBack,
                        Icons.chevron_left,
                        () => Navigator.of(context).maybePop(),
                        flat: true,
                      ),
                    ),
                  ),
                ),
                if (voice)
                  ListenableBuilder(
                    listenable: live,
                    builder: (context, talk) =>
                        widget.note != null || live.active
                        ? talk!
                        : const SizedBox.shrink(),
                    child: PageTalk(
                      live,
                      tap: () => unawaited(_talk()),
                      keys: 0,
                      safe: edge.bottom,
                      typing: false,
                      tools: false,
                      chosen: false,
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
