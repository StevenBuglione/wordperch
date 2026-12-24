import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../glass_surface.dart';
import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'balanced.dart';
import 'bits.dart';
import 'living_card.dart';
import 'look.dart';
import 'named_text.dart';
import 'rise.dart';
import 'thread.dart';

typedef StoryDoors = ({
  VoidCallback close,
  VoidCallback read,
  VoidCallback people,
  VoidCallback quiz,
  void Function(String id) person,
  void Function(int chapter, double at) passage,
});

class RecapPage extends StatefulWidget {
  const RecapPage({
    required this.book,
    required this.moments,
    required this.people,
    required this.title,
    required this.short,
    required this.writing,
    required this.doors,
    this.start,
    super.key,
  });
  final StoryBook book;
  final List<StoryMoment> moments;
  final List<StoryPerson> people;
  final String title, short;
  final bool writing;
  final StoryDoors doors;
  final int? start;

  @override
  State<RecapPage> createState() => _RecapPageState();
}

class _RecapPageState extends State<RecapPage> {
  late int page = widget.start == null ? 0 : widget.start! + 1;
  late final pages = PageController(initialPage: page);

  int get last => widget.moments.length + 1;

  @override
  void dispose() {
    pages.dispose();
    super.dispose();
  }

  void go(int next) {
    if (MediaQuery.disableAnimationsOf(context)) {
      pages.jumpToPage(next);
    } else {
      pages.animateToPage(next, duration: motion(context, 420), curve: curve);
    }
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final words = StoryLook.of(context).words;
    return AnimatedBuilder(
      animation: pages,
      builder: (context, child) => StoryGround(
        lean: pages.hasClients && pages.position.haveDimensions
            ? (pages.page! / last).clamp(0, 1)
            : page / last,
        child: child!,
      ),
      child: Stack(
        children: [
          PageView.builder(
            controller: pages,
            itemCount: last + 1,
            onPageChanged: (next) => setState(() => page = next),
            itemBuilder: (context, i) => SingleChildScrollView(
              padding: EdgeInsets.fromLTRB(
                24,
                safe.top + 78,
                24,
                safe.bottom + 160,
              ),
              child: i == 0
                  ? _Short(widget)
                  : i == last
                  ? _HereNow(widget)
                  : _Moment(widget.moments[i - 1], widget),
            ),
          ),
          Positioned(
            top: safe.top + 8,
            left: 20,
            right: 20,
            child: Row(
              children: [
                StoryRound(Icons.close, words.close, widget.doors.close),
                const Spacer(),
                StoryRound(
                  Icons.people_outline,
                  words.who,
                  widget.doors.people,
                ),
              ],
            ),
          ),
          Positioned(
            left: 20,
            right: 20,
            bottom: safe.bottom + 6,
            child: _Foot(this),
          ),
        ],
      ),
    );
  }
}

class _Foot extends StatelessWidget {
  const _Foot(this.page);
  final _RecapPageState page;

  @override
  Widget build(BuildContext context) {
    final words = StoryLook.of(context).words, now = page.page;
    final end = now == page.last;
    final large = MediaQuery.textScalerOf(context).scale(17) > 25;
    return Column(
      mainAxisSize: MainAxisSize.min,
      spacing: 10,
      children: [
        ThreadHero(
          child: GlassSurface(
            radius: 29,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 13),
              child: StoryThread(
                book: page.widget.book,
                dots: momentDots(page.widget.moments),
                at: now == 0 || end ? null : now - 1,
                numbers: true,
                choose: (i) => page.go(i + 1),
              ),
            ),
          ),
        ),
        Row(
          spacing: 10,
          children: [
            if (end || !large)
              Expanded(
                child: StoryPill(
                  words.keepReading,
                  page.widget.doors.read,
                  quiet: !end,
                  glass: true,
                ),
              ),
            if (!end)
              Expanded(child: StoryPill(words.next, () => page.go(now + 1))),
          ],
        ),
      ],
    );
  }
}

TextStyle storyTitle(StoryLook look, [double size = 36]) => type(
  size,
  book: true,
  optical: true,
  weight: FontWeight.w500,
  color: look.ink,
  height: 1.08,
  tracking: -.8,
);

class _Numeral extends StatelessWidget {
  const _Numeral(this.chapter, {this.where = '', this.who = const []});
  final int chapter;
  final String where;
  final List<StoryPerson> who;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final people = [
      for (final person in who)
        if (person.kind == StoryKind.person) person,
    ].take(4).toList();
    return Semantics(
      label: [
        look.words.chapter(chapter),
        if (where.isNotEmpty) where,
      ].join(', '),
      excludeSemantics: true,
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1,
            child: Text(
              '$chapter',
              style: type(
                104,
                book: true,
                weight: FontWeight.w300,
                color: look.ink.withValues(alpha: look.dark ? .34 : .3),
                height: .86,
                tracking: -5,
              ),
            ),
          ),
          const Spacer(),
          if (people.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(bottom: 10),
              child: FaceStack(people, size: 38, ring: look.ground),
            ),
        ],
      ),
    );
  }
}

class _Settled extends StatelessWidget {
  const _Settled({required this.top, required this.child});
  final Widget top, child;

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final room = MediaQuery.sizeOf(context).height - safe.vertical - 78 - 160;
    return ConstrainedBox(
      constraints: BoxConstraints(minHeight: room),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(padding: const EdgeInsets.only(bottom: 18), child: top),
          child,
        ],
      ),
    );
  }
}

class _Short extends StatelessWidget {
  const _Short(this.recap);
  final RecapPage recap;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), book = recap.book;
    final told = recap.short.isNotEmpty;
    return _Settled(
      top: MediaQuery.textScalerOf(context).scale(17) > 25
          ? const SizedBox.shrink()
          : Align(alignment: Alignment.centerLeft, child: look.jacket),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            look.words.chapters(book.since, book.place),
            style: type(
              15,
              weight: FontWeight.w600,
              color: look.quiet,
              tracking: -.15,
            ),
          ),
          const SizedBox(height: 8),
          Arrive(
            child: Balanced(
              recap.title.isEmpty ? book.title : recap.title,
              storyTitle(look, 40),
              key: ValueKey(recap.title),
            ),
          ),
          const SizedBox(height: 18),
          Arrive(
            child: told
                ? NamedText(
                    recap.short,
                    recap.people,
                    recap.doors.person,
                    key: const ValueKey('told'),
                    size: 21,
                  )
                : _BookLines(recap, key: const ValueKey('lines')),
          ),
          if (!told && recap.writing) ...[
            const SizedBox(height: 18),
            Text(
              look.words.stillWriting,
              style: type(15, color: look.quiet, tracking: -.1),
            ),
          ],
          if (told || !recap.writing) ...[
            const SizedBox(height: 22),
            FaceRow(recap.people.take(5).toList(), recap.doors.person),
          ],
        ],
      ),
    );
  }
}

class _BookLines extends StatelessWidget {
  const _BookLines(this.recap, {super.key});
  final RecapPage recap;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 16,
      children: [
        for (final m in recap.moments.take(2))
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 3,
            children: [
              Text(
                look.words.chapter(m.chapter),
                style: type(13, weight: FontWeight.w600, color: look.quiet),
              ),
              Text(
                quoted(m.line),
                maxLines: 3,
                overflow: TextOverflow.ellipsis,
                style: type(18, book: true, color: look.told, height: 1.38),
              ),
            ],
          ),
      ],
    );
  }
}

class _Moment extends StatefulWidget {
  const _Moment(this.moment, this.recap);
  final StoryMoment moment;
  final RecapPage recap;

  @override
  State<_Moment> createState() => _MomentState();
}

class _MomentState extends State<_Moment> {
  bool open = false;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), m = widget.moment;
    final recap = widget.recap;
    final who = [
      for (final id in m.who) ...recap.people.where((p) => p.id == id),
    ];
    return _Settled(
      top: _Numeral(m.chapter, where: m.where, who: who),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (m.where.isNotEmpty) ...[
            Row(
              spacing: 5,
              children: [
                WpGlyph(Icons.place_outlined, size: 16, color: look.quiet),
                Flexible(
                  child: Text(
                    m.where,
                    style: type(
                      15,
                      weight: FontWeight.w600,
                      color: look.quiet,
                      tracking: -.15,
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 7),
          ],
          if (m.told) ...[
            Balanced(m.title, storyTitle(look)),
            const SizedBox(height: 14),
            NamedText(m.telling, recap.people, recap.doors.person, size: 19),
            Grow(
              320,
              child: open
                  ? Padding(
                      padding: const EdgeInsets.only(top: 12),
                      child: NamedText(
                        m.more,
                        recap.people,
                        recap.doors.person,
                        size: 19,
                      ),
                    )
                  : const SizedBox(width: double.infinity),
            ),
            if (m.more.isNotEmpty && !open)
              Align(
                alignment: AlignmentDirectional.centerStart,
                child: TextButton(
                  style: TextButton.styleFrom(
                    minimumSize: const Size(44, 44),
                    padding: EdgeInsets.zero,
                  ),
                  onPressed: () => setState(() => open = true),
                  child: Text(
                    look.words.more,
                    style: type(
                      16,
                      weight: FontWeight.w600,
                      color: look.ink,
                      tracking: -.2,
                    ),
                  ),
                ),
              )
            else
              const SizedBox(height: 20),
          ] else ...[
            Text(
              recap.writing ? look.words.stillWriting : look.words.bookOnly,
              style: type(15, color: look.quiet),
            ),
            const SizedBox(height: 14),
          ],
          StoryPassage(
            passage: m.passage,
            lit: m.lit,
            chapter: m.chapter,
            marked: m.marked,
            size: m.told ? 18 : 21,
            open: () => recap.doors.passage(m.chapter, m.at),
          ),
        ],
      ),
    );
  }
}

class _HereNow extends StatelessWidget {
  const _HereNow(this.recap);
  final RecapPage recap;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), book = recap.book;
    return _Settled(
      top: _Numeral(book.place),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(look.words.here, style: storyTitle(look, 40)),
          const SizedBox(height: 20),
          StoryPassage(
            passage: book.lastLine,
            lit: '',
            chapter: book.place,
            here: true,
            size: 21,
            open: recap.doors.read,
          ),
          const SizedBox(height: 14),
          StoryPill(look.words.stayed, recap.doors.quiz, quiet: true),
        ],
      ),
    );
  }
}
