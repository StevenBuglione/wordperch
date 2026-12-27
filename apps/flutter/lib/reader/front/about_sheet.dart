import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../data/api/models.g.dart' show AuthorSource, AuthorSourceKind;
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../domain/portrait_place.dart';
import '../../kit.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/shortened.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'author_desk.dart';
import 'fact_strip.dart';
import 'parts.dart';
import 'portrait.dart';
import 'seated_cover.dart';

TextStyle aboutStyle(BuildContext context, {PhoneText size = PhoneText.body}) =>
    type(
      size.size,
      height: 1.36,
      tracking: -size.size * .017,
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
    this.size = PhoneText.body,
    this.lines,
    super.key,
  });
  final String words, name;
  final String? heading;
  final PhoneText size;
  final int? lines;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (heading case final line?) ...[
        text(
          line,
          PhoneText.note.size,
          weight: FontWeight.w600,
          color: quietOnTint(context),
          tracking: -.05,
        ),
        gap(4),
      ],
      Shortened(
        words,
        style: aboutStyle(context, size: size),
        lines: lines ?? (largeText(context) ? 5 : 3),
        label: heading == null ? '$name, $words' : words,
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

Future<void> showLife(
  BuildContext context,
  LibrarySession session,
  CollectionDetail author, {
  AuthorChanges? changes,
}) => _show(context, _LifeStory(session, author, changes));

class _LifeStory extends StatelessWidget {
  const _LifeStory(this.session, this.author, this.changes);
  final AuthorChanges? changes;
  final LibrarySession session;
  final CollectionDetail author;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final biography = author.biography;
    final portrait = author.portrait;
    final pictured =
        portrait != null &&
        PortraitPlace.of(portrait.width, portrait.height) != PortraitPlace.none;
    final large = largeText(context);
    Widget name(BuildContext context, double beside) => WholeWords(
      author.name,
      PhoneText.title.size,
      room: pageRoom(context, beside + 8),
      weight: FontWeight.w700,
      tracking: -.85,
      height: 1.1,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          spacing: 16,
          children: [
            if (pictured)
              ValueListenableBuilder(
                valueListenable: Portraits.of(
                  session,
                ).watch(author.id, portrait.version),
                builder: (context, picture, _) =>
                    picture.settled && picture.image == null
                    ? const SizedBox.shrink()
                    : RoundPortrait(picture.image, 84),
              ),
            Expanded(
              child: large ? const SizedBox.shrink() : name(context, 130),
            ),
            if (changes case final all?) AuthorChangeButton(all),
          ],
        ),
        if (large) ...[
          if (pictured || changes != null) gap(16),
          name(context, 0),
        ],
        gap(18),
        if (biography != null) ...[
          Text(
            biography.text,
            style: aboutStyle(context),
            locale: switch (biography.language?.split('-').first) {
              final code? when code.isNotEmpty => Locale(code),
              _ => null,
            },
          ),
          gap(24),
        ],
        if (livedFact(context, author) case final fact?)
          _Fact(fact.label, [fact.value]),
        if (biography != null)
          _source(words.libraryBiography, biography.source),
        if (pictured) _source(words.libraryPicture, portrait.source),
      ],
    );
  }

  static Widget _source(String label, AuthorSource source) {
    if (source.kind == AuthorSourceKind.admin) return const SizedBox.shrink();
    final link = Uri.tryParse(source.link ?? '');
    final opens =
        link != null && (link.isScheme('https') || link.isScheme('http'));
    return _Fact(
      label,
      [?source.creator, ?source.licence, source.name_],
      open: opens
          ? () =>
                unawaited(launchUrl(link, mode: LaunchMode.externalApplication))
          : null,
    );
  }
}

Future<void> showBlurb(
  BuildContext context,
  String title,
  String words, {
  LibrarySession? session,
  CatalogBook? book,
  String? earlier,
}) => _show(
  context,
  _Blurb(title, words, session: session, book: book, earlier: earlier),
);

class _Blurb extends StatefulWidget {
  const _Blurb(this.title, this.words, {this.session, this.book, this.earlier});
  final String title, words;
  final LibrarySession? session;
  final CatalogBook? book;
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
          if ((widget.session, widget.book) case (final session?, final book?))
            SeatedCover(session, CoverRef.of(book), 92),
          Expanded(
            child: text(
              widget.title,
              PhoneText.heading.size,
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
          context.words.libraryGivesAway(widget.earlier),
          PhoneText.body.size,
          height: 1.36,
          color: quiet(context),
          tracking: -.3,
        ),
        gap(18),
        Press(
          context.words.libraryShowDescription,
          () => setState(() => shown = true),
          Container(
            constraints: const BoxConstraints(minHeight: 48),
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 8),
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: tabFill(Tones.of(context)),
              borderRadius: BorderRadius.circular(UiCorner.floating),
            ),
            child: text(
              context.words.libraryShowDescription,
              PhoneText.body.size,
              weight: FontWeight.w600,
              tracking: -.3,
              align: TextAlign.center,
            ),
          ),
          radius: UiCorner.floating,
          grow: false,
        ),
      ],
    ],
  );
}

class HiddenBlurb extends StatelessWidget {
  const HiddenBlurb(
    this.title,
    this.words, {
    required this.earlier,
    this.session,
    this.book,
    this.size = PhoneText.second,
    super.key,
  });
  final String title, words, earlier;
  final LibrarySession? session;
  final CatalogBook? book;
  final PhoneText size;

  @override
  Widget build(BuildContext context) {
    final show = context.words.libraryShowDescription;
    return Press(
      '$show, $title',
      () => unawaited(
        showBlurb(
          context,
          title,
          words,
          session: session,
          book: book,
          earlier: earlier,
        ),
      ),
      Container(
        constraints: const BoxConstraints(minHeight: 44),
        alignment: AlignmentDirectional.centerStart,
        child: text(show, size.size, color: quiet(context), tracking: -.2),
      ),
      radius: UiCorner.small,
      grow: false,
    );
  }
}

class _Fact extends StatelessWidget {
  const _Fact(this.label, this.lines, {this.open});
  final String label;
  final List<String> lines;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final row = Container(
      constraints: const BoxConstraints(minHeight: 48),
      padding: const EdgeInsets.symmetric(vertical: 10),
      decoration: BoxDecoration(border: Border(top: hairline(context))),
      child: Row(
        spacing: 12,
        children: [
          text(
            label,
            PhoneText.second.size,
            color: quiet(context),
            tracking: -.2,
          ),
          Expanded(
            child: text(
              lines.join('\n'),
              PhoneText.second.size,
              align: TextAlign.end,
              tracking: -.2,
            ),
          ),
          if (open != null)
            WpGlyph(Icons.chevron_right, size: 14, color: quiet(context)),
        ],
      ),
    );
    return switch (open) {
      final run? => Press(
        [label, ...lines].join(', '),
        run,
        row,
        radius: UiCorner.small,
        grow: false,
      ),
      null => MergeSemantics(child: row),
    };
  }
}
