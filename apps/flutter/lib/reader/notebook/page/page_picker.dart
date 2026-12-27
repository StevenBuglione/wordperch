import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/notebook/page_desk.dart';
import '../../../domain/notebook/note_page.dart';
import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../search.dart' show pageIcon;
import '../titles.dart';
import 'sheet.dart';

Future<PageCard?> pickPage(
  BuildContext context,
  LibrarySession session, {
  String? except,
  String? title,
  String? book,
}) async => (await showNotesSheet<PickedPage>(
  context,
  (_) => _PagePicker(session.pages, except, title, book, null),
))?.page;

typedef PickedPage = ({PageCard page, bool replaces});

Future<PickedPage?> pickPictureSpot(
  BuildContext context,
  LibrarySession session, {
  required String title,
  required PageCard? from,
  required bool branch,
  String? book,
}) => showNotesSheet<PickedPage>(
  context,
  (_) => _PagePicker(
    session.pages,
    from?.id,
    title,
    book,
    from == null ? null : (page: from, branch: branch),
  ),
);

class _PagePicker extends StatefulWidget {
  const _PagePicker(this.desk, this.except, this.title, this.book, this.from);
  final PageDesk desk;
  final String? except, title, book;
  final ({PageCard page, bool branch})? from;

  @override
  State<_PagePicker> createState() => _PagePickerState();
}

class _PagePickerState extends State<_PagePicker> {
  final field = TextEditingController();
  Timer? pause;
  int turn = 0;
  bool failed = false;
  List<PageCard>? pages;
  String words = '';

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  @override
  void dispose() {
    pause?.cancel();
    field.dispose();
    super.dispose();
  }

  void _typed(String next) {
    setState(() => words = next.trim());
    pause?.cancel();
    pause = Timer(const Duration(milliseconds: 220), () => unawaited(_look()));
  }

  Future<void> _look() async {
    final now = ++turn;
    try {
      final found = await widget.desk.remote.find(
        words: words.isEmpty ? null : words,
        book: words.isEmpty ? widget.book : null,
      );
      if (!mounted || now != turn) return;
      setState(() {
        failed = false;
        pages = [
          for (final page in found.pages)
            if (page.id != widget.except) page,
        ];
      });
    } on ApiFailure catch (_) {
      if (mounted && now == turn) setState(() => failed = true);
    }
  }

  void _make() {
    final writer = widget.desk.fresh(book: widget.book)..rename(words);
    final card = writer.page!.card;
    widget.desk.close(writer);
    _picked(card);
  }

  void _picked(PageCard page, {bool replaces = false}) =>
      Navigator.of(context).pop((page: page, replaces: replaces));

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final found = pages;
    final known =
        found?.any((page) => page.title.toLowerCase() == words.toLowerCase()) ??
        false;
    Widget row(String title, String? detail, IconData icon, VoidCallback run) =>
        Press(
          title,
          run,
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 56),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 8),
              child: Row(
                children: [
                  SizedBox(
                    width: 36,
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: WpGlyph(icon, size: 21, color: tone.accent),
                    ),
                  ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(title, 17, weight: FontWeight.w500, lines: 2),
                        if (detail != null && detail.isNotEmpty)
                          text(detail, 15, color: tone.coverCaption, lines: 1),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
          grow: false,
          radius: UiCorner.cell,
        );
    return NotesSheet(
      title: widget.title ?? w.pagesLink,
      top: Padding(
        padding: const EdgeInsets.fromLTRB(18, 0, 18, 10),
        child: SheetField(
          field,
          hint: w.pagesFindOrName,
          changed: _typed,
          search: true,
        ),
      ),
      slivers: [
        SliverPadding(
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          sliver: SliverList.list(
            children: [
              if (widget.from case (
                :final page,
                :final branch,
              ) when words.isEmpty)
                for (final replaces in [!branch, branch])
                  row(
                    replaces
                        ? w.pagesReplaceOn(pageTitle(w, page))
                        : w.pagesKeepBoth(pageTitle(w, page)),
                    null,
                    replaces ? Icons.sync : Icons.add,
                    () => _picked(page, replaces: replaces),
                  ),
              if (words.isNotEmpty && !known)
                row(w.pagesNewNamed(words), null, Icons.add, _make),
              if (failed)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 18),
                  child: text(w.pagesUnread, 17, color: tone.coverCaption),
                )
              else if (found != null &&
                  found.isEmpty &&
                  words.isEmpty &&
                  widget.from == null)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 18),
                  child: text(w.pagesNoneToLink, 17, color: tone.coverCaption),
                )
              else
                for (final page in found ?? const <PageCard>[])
                  row(
                    pageTitle(w, page),
                    page.title.isEmpty ? null : page.preview,
                    page.kind == PageKind.person
                        ? Icons.person_outline
                        : widget.title == null
                        ? Icons.link
                        : pageIcon(page.kind),
                    () => _picked(page),
                  ),
            ],
          ),
        ),
      ],
    );
  }
}
