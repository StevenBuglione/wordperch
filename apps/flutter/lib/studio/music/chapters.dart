import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/settings/heading.dart';
import '../../reader/settings/route.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import 'art.dart';
import 'mark.dart';
import 'picker.dart';
import 'rows.dart';
import 'sample.dart';

class ChaptersPage extends StatefulWidget {
  const ChaptersPage(this.state, {this.selecting = const {}, super.key});
  final MusicState state;
  final Set<int> selecting;

  @override
  State<ChaptersPage> createState() => _ChaptersPageState();
}

class _ChaptersPageState extends State<ChaptersPage> {
  late final chosen = {...widget.selecting};
  late bool selecting = chosen.isNotEmpty;
  final rows = [for (final _ in bookChapters) GlobalKey()];
  int? from;
  Set<int> before = {};
  bool adding = true;

  int? at(Offset point) {
    for (final (i, key) in rows.indexed) {
      final box = key.currentContext?.findRenderObject() as RenderBox?;
      if (box == null || !box.attached) continue;
      final y = box.globalToLocal(point).dy;
      if (y >= 0 && y < box.size.height) return i;
    }
    return null;
  }

  void begin(DragStartDetails e) {
    final i = at(e.globalPosition);
    if (i == null) return;
    from = i;
    before = {...chosen};
    adding = !chosen.contains(i);
    drag(e.globalPosition);
  }

  void drag(Offset point) {
    final start = from, end = at(point);
    if (start == null || end == null) return;
    final run = {
      for (var i = 0; i < rows.length; i++)
        if (i >= (start < end ? start : end) &&
            i <= (start < end ? end : start))
          i,
    };
    final next = adding ? before.union(run) : before.difference(run);
    if (next.length == chosen.length && next.containsAll(chosen)) return;
    Haptics.select();
    setState(
      () => chosen
        ..clear()
        ..addAll(next),
    );
  }

  Future<void> apply(Set<int> chapters, ChapterChoice choice) async {
    void put(Music? music) => widget.state.change(() {
      for (final i in chapters) {
        if (choice == ChapterChoice.book) {
          widget.state.chapters.remove(i);
        } else {
          widget.state.chapters[i] = (choice: choice, music: music);
        }
      }
    });
    if (choice == ChapterChoice.music) {
      await openInside<void>(
        context,
        MusicPicker(
          widget.state,
          purpose: chapters.length == 1
              ? 'Use for this chapter'
              : 'Use for ${chapters.length} chapters',
          chosen: (music) {
            put(music);
            Navigator.pop(context);
          },
        ),
      );
    } else {
      put(null);
    }
    if (mounted) {
      setState(() {
        selecting = false;
        chosen.clear();
      });
    }
  }

  Future<void> choose(BuildContext anchor, int i) async {
    final now = widget.state.chapters[i]?.choice ?? ChapterChoice.book;
    final choice = await showGlassMenu<ChapterChoice>(
      anchor,
      dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
      width: 262,
      items: [
        for (final (value, label) in const [
          (ChapterChoice.book, 'Same as the book'),
          (ChapterChoice.music, 'Other music…'),
          (ChapterChoice.silence, 'No music here'),
        ])
          GlassMenuItem(value, label, null, checked: now == value),
      ],
    );
    if (choice != null && mounted) await apply({i}, choice);
  }

  @override
  Widget build(BuildContext context) {
    final bottom = MediaQuery.paddingOf(context).bottom;
    return Scaffold(
      backgroundColor: preferenceBackground(context, sheet: true),
      body: Stack(
        fit: StackFit.expand,
        children: [
          UnderHeading(
            SettingsHeading(
              !selecting
                  ? 'Chapters'
                  : chosen.isEmpty
                  ? 'Choose chapters'
                  : '${chosen.length} chosen',
              actions: [
                GlassSurface(
                  child: Press(
                    selecting ? 'Done' : 'Select',
                    () => setState(() {
                      selecting = !selecting;
                      chosen.clear();
                    }),
                    Container(
                      height: 44,
                      alignment: Alignment.center,
                      padding: const EdgeInsets.symmetric(horizontal: 14),
                      child: MediaQuery.withClampedTextScaling(
                        maxScaleFactor: 1.35,
                        child: text(
                          selecting ? 'Done' : 'Select',
                          16,
                          weight: FontWeight.w500,
                        ),
                      ),
                    ),
                  ),
                ),
              ],
            ),
            ListenableBuilder(
              listenable: widget.state,
              builder: (context, _) => CustomScrollView(
                physics: const BouncingScrollPhysics(
                  parent: AlwaysScrollableScrollPhysics(),
                ),
                slivers: [
                  const SliverToBoxAdapter(child: HeadingRoom()),
                  SliverPadding(
                    padding: EdgeInsets.fromLTRB(
                      20,
                      0,
                      20,
                      (selecting ? 96 : 28) + bottom,
                    ),
                    sliver: SliverToBoxAdapter(child: _list(context)),
                  ),
                ],
              ),
            ),
          ),
          if (selecting && chosen.isNotEmpty)
            Positioned(
              left: 16,
              right: 16,
              bottom: bottom > 0 ? bottom : 16,
              child: _Choices((choice) => apply({...chosen}, choice)),
            ),
        ],
      ),
    );
  }

  Widget _list(BuildContext context) => Stack(
    children: [
      Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(0, 4, 0, 12),
            child: text(
              selecting
                  ? 'Tap chapters, or drag down the circles to take several.'
                  : widget.state.music == null
                  ? 'Tap a chapter to choose its music.'
                  : 'Chapters play ${widget.state.music!.title} unless you '
                        'tap one and choose something else.',
              15,
              color: muted,
              height: 1.3,
            ),
          ),
          for (final (i, title) in bookChapters.indexed)
            Builder(
              key: rows[i],
              builder: (anchor) => _Chapter(
                i + 1,
                title,
                widget.state.chapters[i],
                selected: selecting ? chosen.contains(i) : null,
                last: i == bookChapters.length - 1,
                tap: () => selecting
                    ? setState(
                        () => chosen.contains(i)
                            ? chosen.remove(i)
                            : chosen.add(i),
                      )
                    : choose(anchor, i),
              ),
            ),
        ],
      ),
      if (selecting)
        PositionedDirectional(
          start: 0,
          top: 0,
          bottom: 0,
          width: 40,
          child: GestureDetector(
            behavior: HitTestBehavior.translucent,
            excludeFromSemantics: true,
            onVerticalDragStart: begin,
            onVerticalDragUpdate: (e) => drag(e.globalPosition),
            onVerticalDragEnd: (_) => from = null,
          ),
        ),
    ],
  );
}

class _Chapter extends StatelessWidget {
  const _Chapter(
    this.number,
    this.title,
    this.own, {
    required this.selected,
    required this.last,
    required this.tap,
  });
  final int number;
  final String title;
  final ChapterMusic? own;
  final bool? selected;
  final bool last;
  final VoidCallback tap;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final choice = own?.choice ?? ChapterChoice.book;
    const side = 44.0;
    final line = MusicLine(
      title,
      detail: switch (choice) {
        ChapterChoice.book => 'Same as the book',
        ChapterChoice.silence => 'No music',
        ChapterChoice.music => own?.music?.title,
      },
      strong: choice != ChapterChoice.book,
      leading: switch (choice) {
        ChapterChoice.music => MusicCover(own!.music!, side),
        ChapterChoice.silence => const MusicGlyph(Mark.noNote, side),
        ChapterChoice.book => SizedBox.square(
          dimension: side,
          child: Center(child: text('$number', 17, color: muted)),
        ),
      },
      trailing: selected == null
          ? WpGlyph(
              Icons.unfold_more,
              size: 18,
              color: tones.ink.withValues(alpha: .45),
            )
          : null,
      indent: side + 14,
      divider: !last,
      onTap: tap,
    );
    if (selected case final on?) {
      return Semantics(
        selected: on,
        child: Row(
          children: [
            SizedBox(
              width: 40,
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: _Mark(on: on),
              ),
            ),
            Expanded(child: line),
          ],
        ),
      );
    }
    return line;
  }
}

class _Mark extends StatelessWidget {
  const _Mark({required this.on});
  final bool on;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return AnimatedContainer(
      duration: motion(context, 140),
      width: 25,
      height: 25,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: on ? tones.accent : null,
        border: on
            ? null
            : Border.all(color: tones.ink.withValues(alpha: .34), width: 1.5),
      ),
      child: on
          ? const WpGlyph(Icons.check, size: 16, color: Colors.white)
          : null,
    );
  }
}

class _Choices extends StatelessWidget {
  const _Choices(this.apply);
  final ValueChanged<ChapterChoice> apply;
  @override
  Widget build(BuildContext context) => GlassSurface(
    radius: 32,
    child: Padding(
      padding: const EdgeInsets.all(6),
      child: Row(
        children: [
          for (final (value, label, icon) in const [
            (ChapterChoice.music, 'Other music', MarkGlyph(Mark.note)),
            (ChapterChoice.silence, 'No music', MarkGlyph(Mark.noNote)),
            (
              ChapterChoice.book,
              'Same as book',
              WpGlyph(Icons.menu_book_outlined, size: 22),
            ),
          ])
            Expanded(
              child: Press(
                label,
                () => apply(value),
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 6),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      icon,
                      gap(3),
                      FittedBox(
                        fit: BoxFit.scaleDown,
                        child: text(label, 13, weight: FontWeight.w500),
                      ),
                    ],
                  ),
                ),
                grow: false,
                radius: 26,
              ),
            ),
        ],
      ),
    ),
  );
}
