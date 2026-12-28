import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/music_shelf.dart';
import '../../domain/book_outline.dart' show firstWordsOf;
import '../../domain/music.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/hold_menu.dart';
import '../../ui/menu_look.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/heading.dart';
import '../settings/route.dart';
import 'cover.dart';
import 'desk.dart';
import 'mark.dart';
import 'picker.dart';
import 'rows.dart';

class ChaptersPage extends StatefulWidget {
  const ChaptersPage(this.session, this.choices, {super.key});
  final LibrarySession session;
  final BookChoices choices;

  @override
  State<ChaptersPage> createState() => _ChaptersPageState();
}

class _ChaptersPageState extends State<ChaptersPage> {
  final chosen = <int>{};
  bool selecting = false;
  List<GlobalKey> rows = const [];
  Object? failure;
  BookChoices get choices => widget.choices;
  MusicDesk get desk => widget.session.music;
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

  void toggle(int i) =>
      setState(() => chosen.contains(i) ? chosen.remove(i) : chosen.add(i));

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
    Haptics.selection();
    setState(
      () => chosen
        ..clear()
        ..addAll(next),
    );
  }

  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  Future<void> load() async {
    setState(() => failure = null);
    try {
      await choices.findChapters((edition) async {
        final titles = <String, String>{};
        try {
          final details = await widget.session.catalog.details(choices.book);
          for (final part
              in (details['sections'] as List? ?? []).cast<Json>()) {
            if (part['title'] as String? ??
                    firstWordsOf(part, shownWords.language)
                case final title?) {
              titles[part['href'] as String] = title;
            }
          }
        } on ApiFailure catch (_) {}
        return [
          for (final href in edition.chapters)
            (href: href, title: titles[href]),
        ];
      });
    } on ApiFailure catch (e) {
      if (mounted) setState(() => failure = e);
    }
  }

  Future<void> give(
    Set<int> chapters,
    BookMusicSet set, {
    MusicSource? source,
    MusicItem? item,
  }) => choices.give(
    {for (final i in chapters) choices.chapters[i].href},
    set,
    source: source,
    item: item,
  );

  Future<void> apply(Set<int> chapters, BookMusicSet set) async {
    if (set == BookMusicSet.music) {
      await openInside<void>(
        context,
        MusicPicker(
          widget.session,
          choices,
          purpose: (w) => chapters.length == 1
              ? w.musicUseChapter
              : w.musicUseChapters(chapters.length, chapters.length),
          pick: (source, item) =>
              give(chapters, set, source: source, item: item),
        ),
      );
    } else {
      try {
        await give(chapters, set);
      } on ApiFailure catch (e) {
        if (mounted) toast(context, musicError(context, e));
        return;
      }
    }
    if (mounted) {
      setState(() {
        selecting = false;
        chosen.clear();
      });
    }
  }

  MusicChoice? own(int i) => switch (choices.music) {
    final music? => chapterChoice(music, choices.chapters[i].href),
    null => null,
  };

  BookMusicSet setting(MusicChoice? own) => own == null
      ? BookMusicSet.nothing
      : plays(own)
      ? BookMusicSet.music
      : BookMusicSet.none;

  Future<void> choose(BuildContext anchor, int i) async {
    final now = setting(own(i)), w = context.words;
    final choice = await showGlassMenu<BookMusicSet>(
      anchor,
      dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
      width: 262,
      items: [
        for (final (value, label) in [
          (BookMusicSet.nothing, w.musicSameAsTheBook),
          (BookMusicSet.music, w.musicOtherMenu),
          (BookMusicSet.none, w.musicNoneHere),
        ])
          GlassMenuItem(value, label, null, checked: now == value),
      ],
    );
    if (choice != null && mounted) await apply({i}, choice);
  }

  @override
  Widget build(BuildContext context) {
    final bottom = MediaQuery.paddingOf(context).bottom, w = context.words;
    return Scaffold(
      backgroundColor: preferenceBackground(context, sheet: true),
      body: Stack(
        fit: StackFit.expand,
        children: [
          UnderHeading(
            SettingsHeading(
              !selecting
                  ? w.musicChapters
                  : chosen.isEmpty
                  ? w.musicChooseChapters
                  : w.musicChosen(chosen.length, chosen.length),
              actions: [
                GlassSurface(
                  child: Press(
                    selecting ? w.commonDone : w.musicSelect,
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
                          selecting ? w.commonDone : w.musicSelect,
                          16,
                          weight: FontWeight.w500,
                          phone: PhoneText.body,
                        ),
                      ),
                    ),
                  ),
                ),
              ],
            ),
            ListenableBuilder(
              listenable: choices,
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

  Widget _list(BuildContext context) {
    final w = context.words, book = choices.music?.book;
    final count = choices.chapters.length;
    if (rows.length != count) {
      rows = [for (var i = 0; i < count; i++) GlobalKey()];
    }
    if (failure case final problem?) {
      return Notice(musicError(context, problem), retry: load);
    }
    if (choices.edition == null) {
      return const Padding(
        padding: EdgeInsets.only(top: 60),
        child: Center(child: CircularProgressIndicator.adaptive()),
      );
    }
    return Stack(
      children: [
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(0, 4, 0, 12),
              child: text(
                selecting
                    ? w.musicTakeSeveral
                    : !plays(book)
                    ? w.musicTapChapter
                    : w.musicChaptersPlay(book!.title ?? w.musicTitle),
                15,
                color: muted,
                height: 1.3,
              ),
            ),
            for (final (i, chapter) in choices.chapters.indexed)
              Builder(
                key: rows[i],
                builder: (anchor) => HoldMenu(
                  open: selecting ? null : () => choose(anchor, i),
                  child: _Chapter(
                    desk,
                    i + 1,
                    chapter.title ?? w.readerPagePlace(i + 1, count),
                    own(i),
                    selected: selecting ? chosen.contains(i) : null,
                    last: i == count - 1,
                    tap: () => selecting ? toggle(i) : choose(anchor, i),
                  ),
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
              dragStartBehavior: DragStartBehavior.down,
              onTapUp: (e) {
                if (at(e.globalPosition) case final i?) toggle(i);
              },
              onVerticalDragStart: begin,
              onVerticalDragUpdate: (e) => drag(e.globalPosition),
              onVerticalDragEnd: (_) => from = null,
            ),
          ),
      ],
    );
  }
}

class _Chapter extends StatelessWidget {
  const _Chapter(
    this.desk,
    this.number,
    this.title,
    this.own, {
    required this.selected,
    required this.last,
    required this.tap,
  });
  final MusicDesk desk;
  final int number;
  final String title;
  final MusicChoice? own;
  final bool? selected;
  final bool last;
  final VoidCallback tap;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final w = context.words, own = this.own;
    final other = plays(own) ? own : null;
    const side = 44.0;
    final line = MusicLine(
      title,
      detail: own == null
          ? w.musicSameAsTheBook
          : other == null
          ? w.musicNoneShort
          : !other.available
          ? w.musicMissing
          : other.title ?? w.musicTitle,
      strong: own != null,
      leading: other != null
          ? MusicCover.of(desk, other, side)
          : own != null
          ? const MusicGlyph(Mark.noNote, side)
          : SizedBox.square(
              dimension: side,
              child: Center(child: text('$number', 17, color: muted)),
            ),
      trailing: selected == null
          ? WpGlyph(
              Icons.unfold_more,
              size: MenuLook.picks,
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
  final ValueChanged<BookMusicSet> apply;
  @override
  Widget build(BuildContext context) => GlassSurface(
    radius: 32,
    child: Padding(
      padding: const EdgeInsets.all(6),
      child: Row(
        children: [
          for (final (value, label, icon) in [
            (
              BookMusicSet.music,
              context.words.musicOtherShort,
              const MarkGlyph(Mark.note),
            ),
            (
              BookMusicSet.none,
              context.words.musicNoneShort,
              const MarkGlyph(Mark.noNote),
            ),
            (
              BookMusicSet.nothing,
              context.words.musicSameShort,
              const WpGlyph(Icons.menu_book_outlined, size: 22),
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
