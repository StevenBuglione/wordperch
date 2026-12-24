import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/library_notice.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/adaptive.dart';
import 'books.dart';
import 'home_sections.dart';
import 'jackets.dart';
import 'living_card.dart';
import 'pieces.dart';
import 'resume_ways.dart';

enum LibrarySize { usual, tiny, empty }

class FrontHome extends StatelessWidget {
  const FrontHome({
    this.size = LibrarySize.usual,
    this.moment = CatchUpMoment.away,
    this.scroll,
    this.barStays = false,
    this.second = false,
    super.key,
  });
  final bool barStays, second;
  final LibrarySize size;
  final CatchUpMoment moment;
  final ScrollController? scroll;

  List<Widget> get _sections => switch (size) {
    LibrarySize.empty => const [EmptyShelf()],
    LibrarySize.tiny => const [
      HomeOpening(riverGate, starting: true),
      SizedBox(height: 34),
      SeatedPair([callWild, wallpaper]),
    ],
    LibrarySize.usual => [
      HomeOpening(riverGate, barStays: barStays, second: second),
      SizedBox(height: barStays ? 20 : 30),
      LivingCard(moment),
      const SizedBox(height: 46),
      const NextInSeries(),
      const SizedBox(height: 46),
      const FinishTonight(),
      const SizedBox(height: 50),
      const MarkedLine(),
      const SizedBox(height: 50),
      const AlsoReading(),
      const SizedBox(height: 46),
      const SeasonFeature(),
      const SizedBox(height: 46),
      const WeekOfReading(),
    ],
  };

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: const PhoneHomeTitle(),
    (context, status) => ColoredBox(
      color: size == LibrarySize.empty
          ? Tones.of(context).canvas
          : Colors.transparent,
      child: ListView(
        controller: scroll,
        clipBehavior: Clip.none,
        padding: EdgeInsets.only(
          top: status,
          bottom: PhoneChrome.clearanceOf(context) + 24,
        ),
        children: _sections,
      ),
    ),
  );
}

class HomeOpening extends StatelessWidget {
  const HomeOpening(
    this.book, {
    this.starting = false,
    this.barStays = false,
    this.second = false,
    super.key,
  });
  final bool barStays, second;
  final FrontBook book;
  final bool starting;

  @override
  Widget build(BuildContext context) {
    final share = barStays ? .27 : .355;
    final height = (displayOf(context).h * share).clamp(210.0, 330.0);
    final width = SeatedCover.measure(
      JacketScope.face(context, book),
      height,
      height * .84,
    ).width;
    return Column(
      children: [
        gap(barStays ? 6 : 12),
        CoverButton(book, height),
        gap(barStays ? 14 : 20),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 32),
          child: text(
            book.title,
            28,
            weight: FontWeight.w700,
            tracking: -.85,
            height: 1.09,
            align: TextAlign.center,
            lines: 3,
          ),
        ),
        gap(5),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 32),
          child: text(
            starting
                ? '${book.author}  ·  ${spell(book.minutes)}'
                : 'Chapter 9  ·  18 minutes to go',
            17,
            tracking: -.35,
            color: Tones.of(context).coverCaption,
            align: TextAlign.center,
          ),
        ),
        gap(barStays ? 14 : 18),
        SizedBox(
          width: width < 210 ? 210 : width,
          child: Column(
            spacing: 14,
            children: [
              if (!starting) PlaceLine(book.percent),
              if (second)
                const ResumeAndOther('Resume')
              else
                HoldToChoose(
                  label: starting ? 'Start reading' : 'Resume',
                  width: double.infinity,
                ),
            ],
          ),
        ),
      ],
    );
  }
}

class SeatedPair extends StatelessWidget {
  const SeatedPair(this.books, {this.title = 'Also on your shelf', super.key});
  final String title;
  final List<FrontBook> books;

  @override
  Widget build(BuildContext context) => Column(
    children: [
      Heading(title),
      for (final (i, book) in books.indexed)
        BookRowTile(
          book,
          trailing: spell(book.minutes),
          last: i == books.length - 1,
        ),
    ],
  );
}

class EmptyShelf extends StatelessWidget {
  const EmptyShelf({super.key});

  @override
  Widget build(BuildContext context) {
    final line = Tones.of(context).ink.withValues(alpha: .22);
    return Column(
      children: [
        gap(150),
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          crossAxisAlignment: CrossAxisAlignment.end,
          spacing: 12,
          children: [
            for (final (width, height) in const [
              (62.0, 94.0),
              (82.0, 126.0),
              (70.0, 104.0),
            ])
              Container(
                width: width,
                height: height,
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(4),
                  border: Border.all(color: line, width: 1.2),
                ),
              ),
          ],
        ),
        Container(width: 262, height: 1.2, color: line),
        gap(28),
        text('Your shelf is ready', 28, weight: FontWeight.w700, tracking: -.8),
        gap(6),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 44),
          child: text(
            'Books you add on your server appear here by themselves.',
            17,
            align: TextAlign.center,
            color: quiet(context),
            tracking: -.3,
          ),
        ),
        gap(24),
        const ResumeButton('How to add books', icon: null),
      ],
    );
  }
}
