import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/discovery.dart';
import '../domain/study_entry.dart';
import '../kit.dart';
import '../ui/expand_mark.dart';
import '../ui/wp_glyph.dart';
import 'book_overview.dart';
import 'book_year.dart';
import 'components.dart';
import 'front/about_sheet.dart';
import 'front/series_order.dart';
import 'i18n/language.dart';
import 'i18n/language_names.dart';
import 'notes/placed.dart';
import 'wide/book_facts.dart';

class BookSynopsis extends StatelessWidget {
  const BookSynopsis(
    this.detail, {
    required this.whole,
    required this.showWhole,
    super.key,
  });
  final Details detail;
  final bool whole;
  final VoidCallback showWhole;

  @override
  Widget build(BuildContext context) {
    final summary = (detail.about['summary'] as String?)?.trim();
    if (summary == null || summary.isEmpty) return const SizedBox.shrink();
    if (SeriesOrder.before(detail) case final earlier?) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(20, 8, 20, 4),
        child: HiddenBlurb(
          detail.book.title,
          summary,
          earlier: earlier,
          size: PhoneText.body,
        ),
      );
    }
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 16, 20, 12),
      child: AnimatedSize(
        duration: motion(context, 320),
        curve: curve,
        alignment: Alignment.topCenter,
        child: whole
            ? SizedBox(
                width: double.infinity,
                child: Text(summary, style: _style(context)),
              )
            : _ShortSynopsis(summary, _style(context), showWhole),
      ),
    );
  }

  static TextStyle _style(BuildContext context) => type(
    17,
    height: 1.36,
    tracking: -.3,
    optical: true,
    bold: MediaQuery.boldTextOf(context),
    color: Tones.of(context).coverCaption,
  );
}

class _ShortSynopsis extends StatelessWidget {
  const _ShortSynopsis(this.summary, this.style, this.open);
  final String summary;
  final TextStyle style;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final flat = summary.replaceAll(RegExp(r'\s+'), ' ');
      final more = TextSpan(
        text: '…  ',
        style: style,
        children: [
          TextSpan(
            text: context.words.libraryMore,
            style: style.copyWith(
              color: Tones.of(context).ink,
              fontWeight: FontWeight.w600,
            ),
          ),
        ],
      );
      final measure = TextPainter(
        text: more,
        textDirection: Directionality.of(context),
        textScaler: MediaQuery.textScalerOf(context),
        maxLines: 4,
      )..layout(maxWidth: box.maxWidth);
      final room = measure.width;
      measure
        ..text = TextSpan(text: flat, style: style)
        ..layout(maxWidth: box.maxWidth);
      if (!measure.didExceedMaxLines) {
        measure.dispose();
        return SizedBox(
          width: double.infinity,
          child: Text(summary, style: style),
        );
      }
      final last = measure.computeLineMetrics().last;
      final end = measure
          .getPositionForOffset(
            Offset(box.maxWidth - room - 8, last.baseline - last.ascent / 2),
          )
          .offset;
      measure.dispose();
      final space = flat.lastIndexOf(' ', end);
      final kept = flat
          .substring(0, space > 0 ? space : end)
          .replaceFirst(RegExp(r'[\s.,;:]+$'), '');
      return Press(
        '${context.words.readerAboutBook}, $summary',
        open,
        SizedBox(
          width: double.infinity,
          child: Text.rich(
            TextSpan(text: kept, style: style, children: [more]),
            maxLines: 4,
          ),
        ),
        radius: 8,
        grow: false,
      );
    },
  );
}

class BookInformation extends StatelessWidget {
  const BookInformation(
    this.detail, {
    required this.writer,
    required this.series,
    this.told = false,
    super.key,
  });
  final Details detail;
  final ValueChanged<String> writer;
  final VoidCallback? series;
  final bool told;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final about = detail.about;
    final people = detail.writers;
    final languages = languageNames(w);
    final d = displayOf(context);
    final phone = d.mobile && !d.short;
    final above = FactsAbove.of(context);
    Widget fact(String label, Widget child) {
      if (phone) {
        final stacked =
            MediaQuery.textScalerOf(context).scale(1) > 1.25 ||
            MediaQuery.sizeOf(context).width < (told ? 300 : 350);
        final title = text(label, 16, color: muted, phone: PhoneText.second);
        return Container(
          constraints: const BoxConstraints(minHeight: 50),
          decoration: BoxDecoration(
            border: Border(
              bottom: BorderSide(
                color: Tones.of(context).ink.withValues(alpha: .15),
                width: .7,
              ),
            ),
          ),
          child: stacked
              ? Padding(
                  padding: const EdgeInsets.symmetric(vertical: 10),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [title, gap(4), child],
                  ),
                )
              : Row(
                  children: [
                    SizedBox(width: 108, child: title),
                    gap(8),
                    Expanded(
                      child: Align(
                        alignment: AlignmentDirectional.centerEnd,
                        child: child,
                      ),
                    ),
                  ],
                ),
        );
      }
      return Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 16,
        children: [
          SizedBox(
            width: 110,
            child: text(label, 14, color: muted, phone: PhoneText.second),
          ),
          Expanded(child: child),
        ],
      );
    }

    Widget link(String label, VoidCallback tap) => phone
        ? Press(
            label,
            tap,
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 48),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Flexible(
                    child: text(
                      label,
                      16,
                      weight: FontWeight.w500,
                      tracking: -.2,
                      phone: PhoneText.body,
                    ),
                  ),
                  gap(4),
                  const WpGlyph(Icons.chevron_right, size: 17, color: muted),
                ],
              ),
            ),
            grow: false,
            radius: 8,
          )
        : Press(
            label,
            tap,
            text(label, 14, bold: true, phone: PhoneText.second),
            radius: 6,
          );
    final seriesName =
        detail.seriesLine(w, short: true) ?? detail.series['name'] as String?;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: phone ? 0 : 8,
      children: [
        if (!told) ...[
          switch ((about['summary'] as String?, SeriesOrder.before(detail))) {
            (final summary?, final earlier?) => HiddenBlurb(
              detail.book.title,
              summary,
              earlier: earlier,
              size: PhoneText.body,
            ),
            (final summary, _) => text(
              summary ?? w.libraryBookNoDescription,
              phone ? 18 : 16,
              height: phone ? 1.38 : 1.5,
              tracking: phone ? -.25 : 0,
              phone: PhoneText.body,
            ),
          },
          gap(phone ? 22 : 2),
        ],
        if (above && people.length < 2)
          const SizedBox.shrink()
        else if (people.isNotEmpty)
          fact(
            w.libraryBookFactAuthors(people.length),
            Wrap(
              spacing: 12,
              runSpacing: 12,
              children: [for (final p in people) link(p, () => writer(p))],
            ),
          )
        else if (detail.book.author case final name?)
          fact(w.libraryBookFactAuthors(1), link(name, () => writer(name))),
        if (seriesName != null)
          fact(
            w.libraryBookFactSeries,
            series == null
                ? text(seriesName, phone ? 17 : 14)
                : link(seriesName, series!),
          ),
        for (final year in yearFacts(context, detail))
          if (!above || year.name != w.addingFactFirstPublished)
            fact(year.name, text(year.value, phone ? 17 : 14)),
        if (detail.genres.length > (above ? 1 : 0))
          fact(
            w.libraryBookFactGenres,
            text(detail.genres.join(', '), phone ? 17 : 14),
          ),
        if (about['language'] case final String code)
          fact(
            w.libraryBookFactLanguage,
            text(languages[code.toLowerCase()] ?? code, phone ? 17 : 14),
          ),
        if (about['pages'] case final pages?)
          fact(w.libraryBookFactPages, text('$pages', phone ? 17 : 14)),
        if (about['words'] case final int words)
          fact(
            w.libraryBookFactWords,
            text(
              words >= 1000
                  ? w.libraryBookWordsThousands((words + 500) ~/ 1000)
                  : '$words',
              phone ? 17 : 14,
            ),
          ),
        if (about['isbn'] case final isbn?)
          fact('ISBN', text('$isbn', phone ? 17 : 14)),
        if (phone && detail.starting) ...[
          gap(20),
          BeforeReading(detail, told: told),
        ],
      ],
    );
  }
}

class BookNotes extends StatelessWidget {
  const BookNotes(this.detail, this.open, {super.key});
  final Details detail;
  final ValueChanged<Json> open;

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    if (detail.notes.isEmpty) {
      return text(
        context.words.libraryBookNotesEmpty,
        tv ? 24 : 15,
        color: muted,
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 16,
      children: [
        for (final note in detail.notes)
          Builder(
            builder: (c) {
              final chapter = placeLabel(
                c.words,
                note['chapter'] as String? ?? '',
              );
              final quote = note['quote'] as String?;
              final raw = note['body'] as String? ?? '';
              final words = raw == quote ? null : noteWords(raw);
              final body = raw == quote ? '' : noteText(raw);
              final linked =
                  detail.canRead &&
                  note['bookId'] == detail.book.id &&
                  note['href'] != null;
              final d = displayOf(context);
              final card = d.mobile && !d.short
                  ? _Passage(chapter, quote, words, linked)
                  : Container(
                      padding: EdgeInsets.all(tv ? 24 : 16),
                      decoration: pane(
                        radius: onPhone(context, UiCorner.card, 16),
                        fill: Tones.of(context).surface(context),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: 8,
                        children: [
                          if (chapter.isNotEmpty)
                            text(chapter, tv ? 22 : 13, color: muted),
                          if (quote != null)
                            text(
                              quote,
                              tv ? 28 : 19,
                              book: true,
                              height: 1.38,
                              phone: PhoneText.body,
                            ),
                          if (body.isNotEmpty)
                            text(
                              body,
                              tv ? 24 : 16,
                              height: 1.45,
                              phone: PhoneText.body,
                            ),
                        ],
                      ),
                    );
              if (!linked) return card;
              return Press(
                [chapter, ?quote, body].where((v) => v.isNotEmpty).join(', '),
                () => open(note),
                card,
                radius: onPhone(context, UiCorner.card, 16),
              );
            },
          ),
      ],
    );
  }
}

class _Passage extends StatelessWidget {
  const _Passage(this.chapter, this.quote, this.words, this.linked);
  final String chapter;
  final NoteWords? words;
  final String? quote;
  final bool linked;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final body = words?.front ?? '', answer = words?.back ?? '';
    final split = answer.isEmpty ? body.indexOf('\n\n') : body.length;
    final titled = split > 0 && (answer.isNotEmpty || split <= 60);
    final prose = answer.isNotEmpty
        ? answer
        : titled
        ? body.substring(split).trimLeft()
        : body;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 12,
      children: [
        Row(
          children: [
            Expanded(child: text(chapter, 15, bold: true, color: muted)),
            if (linked)
              const WpGlyph(Icons.chevron_right, size: 18, color: muted),
          ],
        ),
        if (quote != null && quote!.trim().isNotEmpty)
          Container(
            decoration: BoxDecoration(
              border: BorderDirectional(
                start: BorderSide(width: 3, color: tones.notice),
              ),
            ),
            padding: const EdgeInsetsDirectional.only(start: 13),
            child: text(
              quote!,
              21,
              book: true,
              height: 1.34,
              phone: PhoneText.lead,
            ),
          ),
        if (titled)
          text(
            body.substring(0, split),
            19,
            bold: true,
            tracking: -.35,
            phone: PhoneText.body,
          ),
        if (prose.isNotEmpty) text(prose, 17, height: 1.4),
        Divider(color: tones.control, height: 24, thickness: .6),
      ],
    );
  }
}

class BookGuide extends StatelessWidget {
  const BookGuide(this.detail, {super.key});
  final Details detail;
  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).couch) {
      return Column(
        children: [
          for (final info in detail.enrichments)
            ExpansionTile(
              trailing: const ExpandMark(),
              tilePadding: EdgeInsets.zero,
              title: Text(info['title'] as String),
              children: [
                ListTile(
                  title: Text(info['valueText'] as String),
                  subtitle: Text(info['quote'] as String? ?? ''),
                ),
              ],
            ),
        ],
      );
    }
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      padding: const EdgeInsets.symmetric(horizontal: 90),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 28,
        children: [
          for (final info in detail.enrichments)
            Container(
              width: 520,
              padding: const EdgeInsets.all(26),
              decoration: pane(radius: 22),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 12,
                children: [
                  if (info['category'] case final String name)
                    text(name, 22, color: muted, phone: PhoneText.lead),
                  text(
                    info['title'] as String,
                    26,
                    bold: true,
                    lines: 2,
                    phone: PhoneText.heading,
                  ),
                  text(
                    info['valueText'] as String,
                    26,
                    book: !displayOf(context).mobile,
                    height: 1.4,
                    lines: 6,
                    phone: PhoneText.heading,
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
