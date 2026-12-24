import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/i18n/language.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/shortened.dart';
import '../../ui/wp_glyph.dart';
import 'books.dart';
import 'jackets.dart';
import 'lives.dart';
import 'pieces.dart';
import 'portrait.dart';

TextStyle aboutStyle(BuildContext context, {double size = 17}) => type(
  size,
  height: 1.36,
  tracking: -size * .017,
  optical: true,
  bold: MediaQuery.boldTextOf(context),
  color: Tones.of(context).coverCaption,
);

class AboutText extends StatelessWidget {
  const AboutText(
    this.words, {
    required this.open,
    required this.name,
    this.heading,
    this.size = 17,
    super.key,
  });
  final String words, name;
  final String? heading;
  final double size;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (heading case final line? when line.isNotEmpty) ...[
        text(
          line,
          13,
          weight: FontWeight.w600,
          color: quietOnTint(context),
          tracking: -.05,
        ),
        gap(4),
      ],
      Shortened(
        words,
        style: aboutStyle(context, size: size),
        lines: largeText(context) ? 5 : 3,
        label: '$name, $words',
        more: context.words.libraryMore,
        open: open,
      ),
    ],
  );
}

Future<void> _show(BuildContext context, Widget child) => showReaderSheet<void>(
  context: context,
  rounded: true,
  backgroundColor: Tones.of(context).raised,
  constraints: BoxConstraints(
    maxWidth: UiSize.sheet,
    maxHeight: MediaQuery.sizeOf(context).height * .86,
  ),
  builder: (_) => _Sheet(child),
);

class _Sheet extends StatelessWidget {
  const _Sheet(this.child);
  final Widget child;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      const SheetGrip(),
      Flexible(
        child: SingleChildScrollView(
          padding: EdgeInsets.fromLTRB(
            24,
            18,
            24,
            28 + MediaQuery.viewPaddingOf(context).bottom,
          ),
          child: SizedBox(width: double.infinity, child: child),
        ),
      ),
    ],
  );
}

Future<void> showLife(BuildContext context, String name, Life life) {
  final picture = Portraits.of(context, life.portrait);
  return _show(context, _LifeStory(name, life, picture));
}

class _LifeStory extends StatelessWidget {
  const _LifeStory(this.name, this.life, this.picture);
  final String name;
  final Life life;
  final ui.Image? picture;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Row(
        spacing: 16,
        children: [
          if (picture case final face?) RoundPortrait(face, 84),
          Expanded(
            child: text(name, 28, book: true, optical: true, height: 1.1),
          ),
        ],
      ),
      gap(18),
      if (life.text.isNotEmpty) ...[
        Text(life.text, style: aboutStyle(context)),
        gap(24),
      ],
      for (final (label, value) in [
        ('Lived', life.years),
        ('From', life.from),
        ('Language', life.languages),
      ])
        if (value.isNotEmpty) _Fact(label, value),
      if (life.text.isNotEmpty)
        const _Fact('Biography', 'Wikipedia\nCC BY-SA 4.0', opens: true),
      if ((picture, life.portrait) case (_?, final portrait?))
        _Fact(
          'Picture',
          '${portrait.maker.isEmpty ? 'Maker unknown' : portrait.maker}\n'
              'Public domain, Wikimedia Commons',
          opens: true,
        ),
    ],
  );
}

Future<void> showBlurb(
  BuildContext context,
  String title,
  String words, {
  FrontBook? book,
  String? earlier,
}) => _show(context, _Blurb(title, words, book: book, earlier: earlier));

class _Blurb extends StatefulWidget {
  const _Blurb(this.title, this.words, {this.book, this.earlier});
  final String title, words;
  final FrontBook? book;
  final String? earlier;

  @override
  State<_Blurb> createState() => _BlurbState();
}

class _BlurbState extends State<_Blurb> {
  late bool shown = widget.earlier == null;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Row(
        spacing: 16,
        children: [
          if (widget.book case final book?) SeatedCover(book, 92),
          Expanded(
            child: text(
              widget.title,
              22,
              weight: FontWeight.w700,
              tracking: -.55,
              height: 1.15,
            ),
          ),
        ],
      ),
      gap(18),
      if (shown)
        Text(widget.words, style: aboutStyle(context))
      else ...[
        text(
          'This can give away what happens in ${widget.earlier}.',
          17,
          height: 1.36,
          color: quiet(context),
          tracking: -.3,
        ),
        gap(18),
        Press(
          'Show description',
          () => setState(() => shown = true),
          Container(
            height: 48,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: tabFill(Tones.of(context)),
              borderRadius: BorderRadius.circular(48),
            ),
            child: text(
              'Show description',
              17,
              weight: FontWeight.w600,
              tracking: -.3,
            ),
          ),
          radius: 48,
          grow: false,
        ),
      ],
    ],
  );
}

class _Fact extends StatelessWidget {
  const _Fact(this.label, this.value, {this.opens = false});
  final String label, value;
  final bool opens;

  @override
  Widget build(BuildContext context) => Container(
    constraints: const BoxConstraints(minHeight: 48),
    padding: const EdgeInsets.symmetric(vertical: 10),
    decoration: BoxDecoration(
      border: Border(
        top: BorderSide(
          width: .5,
          color: Tones.of(context).ink.withValues(alpha: .16),
        ),
      ),
    ),
    child: Row(
      spacing: 12,
      children: [
        text(label, 15, color: quiet(context), tracking: -.2),
        Expanded(child: text(value, 15, align: TextAlign.end, tracking: -.2)),
        if (opens)
          WpGlyph(Icons.chevron_right, size: 14, color: quiet(context)),
      ],
    ),
  );
}
