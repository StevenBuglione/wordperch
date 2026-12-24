import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/shimmer.dart';
import '../../ui/wp_glyph.dart';
import '../front/books.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival.dart';
import 'question_card.dart';

const arrivalCover = 144.0;

class ArrivalCard extends StatelessWidget {
  const ArrivalCard(
    this.arrival, {
    this.open,
    this.coverKey,
    this.coverShown = true,
    super.key,
  });
  final Arrival arrival;
  final VoidCallback? open;
  final Key? coverKey;
  final bool coverShown;

  @override
  Widget build(BuildContext context) {
    final book = arrival.book;
    final question = arrival.question;
    final still = MediaQuery.disableAnimationsOf(context);
    return AnimatedContainer(
      duration: still ? Duration.zero : const Duration(milliseconds: 520),
      curve: Curves.easeOut,
      margin: const EdgeInsets.symmetric(horizontal: pageEdge),
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: Color.alphaBlend(
          book == null || question != null
              ? tabFill(Tones.of(context))
              : JacketScope.tint(context, book),
          Tones.of(context).canvas,
        ),
        borderRadius: BorderRadius.circular(24),
      ),
      child: question == null ? _Story(this) : QuestionBody(arrival, question),
    );
  }
}

class _Story extends StatelessWidget {
  const _Story(this.card);
  final ArrivalCard card;

  @override
  Widget build(BuildContext context) {
    final arrival = card.arrival;
    final failed = arrival.stage == Coming.failed;
    final high = failed ? 96.0 : arrivalCover;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SizedBox(
          key: card.coverKey,
          width: high * 2 / 3,
          height: high,
          child: Opacity(
            opacity: card.coverShown ? 1 : 0,
            child: ArrivingCover(arrival, high),
          ),
        ),
        gap(16),
        Expanded(
          child: ConstrainedBox(
            constraints: BoxConstraints(minHeight: high),
            child: _words(context, arrival),
          ),
        ),
      ],
    );
  }

  Widget _words(BuildContext context, Arrival arrival) {
    final book = arrival.book;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisAlignment: MainAxisAlignment.spaceBetween,
      children: [
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              book?.title ?? arrival.file,
              book == null ? 17 : 20,
              weight: book == null ? FontWeight.w500 : FontWeight.w700,
              tracking: book == null ? -.35 : -.5,
              height: 1.16,
              lines: 2,
            ),
            if (book != null && book.author.isNotEmpty) ...[
              gap(2),
              text(
                book.author,
                15,
                lines: 1,
                color: quietOnTint(context),
                tracking: -.2,
              ),
            ],
            if (arrival.moving) ...[
              gap(12),
              SentLine(arrival.part, still: arrival.stage == Coming.paused),
              gap(7),
              text(arrival.weight, 13, color: quietOnTint(context)),
            ],
            if (arrival.told case final told?) ...[
              gap(10),
              ToldLine(told, card.open),
            ],
          ],
        ),
        if (!arrival.moving) ArrivalActions(arrival),
      ],
    );
  }
}

class SentLine extends StatelessWidget {
  const SentLine(this.part, {this.still = false, super.key});
  final double part;
  final bool still;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return ClipRRect(
      borderRadius: BorderRadius.circular(4),
      child: LinearProgressIndicator(
        value: part,
        minHeight: 4,
        backgroundColor: ink.withValues(alpha: .14),
        color: ink.withValues(alpha: still ? .4 : .86),
      ),
    );
  }
}

class ToldLine extends StatelessWidget {
  const ToldLine(this.told, this.open, {super.key});
  final Told told;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    TextStyle style(FontWeight weight) => type(
      15,
      color: ink.withValues(alpha: .9),
      tracking: -.2,
      height: 1.32,
      weight: weight,
      optical: true,
    );
    final line = Text.rich(
      TextSpan(
        style: style(FontWeight.w400),
        children: [
          TextSpan(text: told.before),
          TextSpan(text: told.place, style: style(FontWeight.w600)),
          TextSpan(text: told.after),
          if (told.place.isNotEmpty)
            WidgetSpan(
              alignment: PlaceholderAlignment.middle,
              child: Padding(
                padding: const EdgeInsets.only(left: 2),
                child: WpGlyph(
                  Icons.chevron_right,
                  size: 14,
                  color: ink.withValues(alpha: .7),
                ),
              ),
            ),
        ],
      ),
    );
    if (told.place.isEmpty) return Semantics(liveRegion: true, child: line);
    return Press(told.whole, open ?? () {}, line, radius: 8, grow: false);
  }
}

class Pill extends StatelessWidget {
  const Pill(this.label, this.run, {this.strong = false, super.key});
  final String label;
  final VoidCallback run;
  final bool strong;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final face = tones == Tones.paper ? tones.canvas : Colors.black;
    return Press(
      label,
      run,
      Container(
        constraints: const BoxConstraints(minHeight: 36),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 7),
        decoration: BoxDecoration(
          color: strong ? tones.ink : tones.ink.withValues(alpha: .13),
          borderRadius: BorderRadius.circular(36),
        ),
        child: Text(
          label,
          style: type(
            15,
            weight: FontWeight.w600,
            tracking: -.2,
            color: strong ? face : tones.ink,
            optical: true,
          ),
        ),
      ),
      grow: false,
    );
  }
}

enum ArrivalChoice { share, details, collection, remove }

class ArrivalActions extends StatelessWidget {
  const ArrivalActions(this.arrival, {super.key});
  final Arrival arrival;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 12),
    child: Row(
      children: [
        Expanded(
          child: Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              if (arrival.readable) Pill('Read', () {}, strong: true),
              if (arrival.undo) Pill('Undo', () {}),
              if (arrival.elsewhere) Pill('Add another place to look', () {}),
              if (arrival.again) Pill('Try again', () {}),
              if (arrival.stage == Coming.failed && !arrival.again)
                Pill('OK', () {}),
            ],
          ),
        ),
        if (arrival.onlyYou) const _OnlyYou(),
      ],
    ),
  );
}

class _OnlyYou extends StatelessWidget {
  const _OnlyYou();

  @override
  Widget build(BuildContext context) => GlassMenuButton<ArrivalChoice>(
    label: 'Only you can see this book',
    choose: (_) {},
    items: const [
      GlassMenuItem(
        ArrivalChoice.share,
        'Share with everyone here',
        Icons.people_outline,
      ),
      GlassMenuItem(ArrivalChoice.details, 'Book details', Icons.info_outline),
      null,
      GlassMenuItem(
        ArrivalChoice.remove,
        'Remove from library',
        Icons.delete_outline,
        destructive: true,
      ),
    ],
    child: SizedBox(
      height: 36,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 5,
        children: [
          WpGlyph(Icons.lock_outline, size: 15, color: quietOnTint(context)),
          text('Only you', 13, color: quietOnTint(context)),
        ],
      ),
    ),
  );
}

class ArrivingCover extends StatelessWidget {
  const ArrivingCover(this.arrival, this.height, {super.key});
  final Arrival arrival;
  final double height;

  @override
  Widget build(BuildContext context) {
    final book = arrival.book;
    final still = MediaQuery.disableAnimationsOf(context);
    return AnimatedSwitcher(
      duration: still ? Duration.zero : const Duration(milliseconds: 620),
      switchInCurve: Curves.easeOutCubic,
      switchOutCurve: const Interval(.6, 1),
      layoutBuilder: (now, before) =>
          Stack(alignment: Alignment.topLeft, children: [...before, ?now]),
      transitionBuilder: (child, t) => FadeTransition(
        opacity: t,
        child: ScaleTransition(
          scale: Tween(begin: .94, end: 1.0).animate(t),
          child: child,
        ),
      ),
      child: book == null ? BlankCover(height, arrival.stage) : _seat(book),
    );
  }

  Widget _seat(FrontBook book) =>
      SeatedCover(book, height, widest: height * 2 / 3, key: ObjectKey(book));
}

class BlankCover extends StatelessWidget {
  const BlankCover(this.height, this.stage, {super.key});
  final double height;
  final Coming stage;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final cover = Container(
      width: height * 2 / 3,
      height: height,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(4),
        color: ink.withValues(alpha: .1),
        border: Border.all(color: ink.withValues(alpha: .2), width: .8),
      ),
      alignment: Alignment.center,
      child: switch (stage) {
        Coming.failed => WpGlyph(
          Icons.article_outlined,
          size: height * .3,
          color: ink.withValues(alpha: .5),
        ),
        _ => null,
      },
    );
    return stage == Coming.sending ? Shimmer(cover) : cover;
  }
}
