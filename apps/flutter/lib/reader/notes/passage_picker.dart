import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/edition.dart';
import '../../domain/paragraphs.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';

typedef _Contents = ({Edition edition, List<String?> titles});

class PassagePicker extends StatefulWidget {
  const PassagePicker(
    this.api, {
    required this.book,
    required this.quote,
    super.key,
  });
  final Api api;
  final String book, quote;
  @override
  State<PassagePicker> createState() => _PassagePickerState();
}

class _PassagePickerState extends State<PassagePicker> {
  late Future<_Contents> contents = load();

  Future<_Contents> load() async {
    final edition = await Editions(widget.api).prepare(widget.book);
    final details = await Catalog(widget.api).details(widget.book);
    final titles = {
      for (final section in (details['sections'] as List? ?? []).cast<Json>())
        section['href']: (section['title'] as String?)?.trim(),
    };
    return (
      edition: edition,
      titles: [for (final href in edition.chapters) titles[href]],
    );
  }

  Future<void> open(Edition edition, String href, String title) async {
    final spot = await showPage<Json>(
      context,
      _Paragraphs(widget.api, edition, href, title),
    );
    if (mounted && spot != null) Navigator.pop(context, spot);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Subpage.flowing(
      w.readerPlaceChoose,
      (context) => _bounded(
        Pending(
          contents,
          (book) {
            final rows = [
              for (final (i, href) in book.edition.chapters.indexed)
                (
                  href,
                  switch (book.titles[i]) {
                    final String title when title.isNotEmpty => title,
                    _ => w.libraryChapter(i + 1),
                  },
                ),
            ];
            return ListView(
              padding: _edges(context),
              children: [
                PhoneGroup([
                  Padding(
                    padding: const EdgeInsets.fromLTRB(20, 14, 18, 16),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 6,
                      children: [
                        text(
                          w.readerPlaceYourPassage,
                          PhoneType.detail,
                          color: muted,
                        ),
                        text(
                          widget.quote,
                          18,
                          book: true,
                          lines: 4,
                          phone: PhoneText.body,
                        ),
                      ],
                    ),
                  ),
                ]),
                PhoneGroup([
                  for (final (href, title) in rows)
                    PhoneRow(
                      title,
                      onTap: () => open(book.edition, href, title),
                    ),
                ], title: w.libraryBookChapters),
              ],
            );
          },
          retry: () => setState(() {
            contents = load();
          }),
        ),
      ),
    );
  }
}

class _Paragraphs extends StatefulWidget {
  const _Paragraphs(this.api, this.edition, this.href, this.title);
  final Api api;
  final Edition edition;
  final String href, title;
  @override
  State<_Paragraphs> createState() => _ParagraphsState();
}

class _ParagraphsState extends State<_Paragraphs> {
  late Future<List<Paragraph>> paragraphs = load();
  Future<List<Paragraph>> load() async => paragraphsOf(
    await Editions(widget.api).chapter(widget.edition, widget.href),
  );

  @override
  Widget build(BuildContext context) => Subpage.flowing(
    widget.title,
    (context) => _bounded(
      Pending(
        paragraphs,
        (found) => ListView.builder(
          padding: _edges(context),
          itemCount: found.length + 1,
          itemBuilder: (context, i) {
            if (i == 0) {
              return Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(14, 0, 14, 12),
                child: text(
                  context.words.readerPlaceChooseHint,
                  PhoneType.heading,
                  color: muted,
                ),
              );
            }
            final paragraph = found[i - 1];
            return Press(
              paragraph.text,
              () => Navigator.pop<Json>(context, {
                'href': widget.href,
                'start': paragraph.start,
                'end': paragraph.end,
              }),
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 14,
                  vertical: 10,
                ),
                child: SizedBox(
                  width: double.infinity,
                  child: text(
                    paragraph.text,
                    18,
                    book: true,
                    height: 1.45,
                    phone: PhoneText.body,
                  ),
                ),
              ),
              radius: onPhone(context, UiCorner.card, 16),
              grow: false,
            );
          },
        ),
        retry: () => setState(() {
          paragraphs = load();
        }),
      ),
    ),
  );
}

Widget _bounded(Widget child) => Center(
  child: ConstrainedBox(
    constraints: const BoxConstraints(maxWidth: 790),
    child: child,
  ),
);

EdgeInsets _edges(BuildContext context) =>
    HeadingRoom.inset(context) +
    EdgeInsets.fromLTRB(
      18,
      8,
      18,
      MediaQuery.viewPaddingOf(context).bottom + 24,
    );
