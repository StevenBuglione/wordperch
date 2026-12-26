import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../domain/book_outline.dart';
import '../../kit.dart';
import '../../ui/reader_sheet.dart';
import '../book_parts.dart';
import '../components.dart';
import '../contents/rows.dart' show ContentsLine;
import '../i18n/language.dart';
import '../library_session.dart';
import '../themes/controls.dart' show RoundTool;

typedef TvPlace = ({String href, int offset});

Future<TvPlace?> showTvContents(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  required int section,
  required int offset,
}) => showReaderSheet<TvPlace>(
  context: context,
  rounded: true,
  backgroundColor: Tones.of(context).raised,
  constraints: const BoxConstraints(maxWidth: 540),
  builder: (_) => TvContents(session, book, section, offset),
);

class TvContents extends StatefulWidget {
  const TvContents(
    this.session,
    this.book,
    this.section,
    this.offset, {
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final int section, offset;
  @override
  State<TvContents> createState() => _TvContentsState();
}

class _TvContentsState extends State<TvContents> {
  static const _row = 49.0;
  late var _asked = _load();
  final _here = GlobalKey();

  Future<({List<OutlineEntry> rows, List<String> hrefs})> _load() async {
    final details = await Catalog(widget.session.api).details(widget.book.id);
    final sections = (details['sections'] as List? ?? []).cast<Json>();
    final hrefs = [for (final part in sections) part['href'] as String];
    final named = outlineOf(
      (details['contents'] as List? ?? []).cast<Json>(),
      hrefs,
    );
    WidgetsBinding.instance.addPostFrameCallback((_) => _showHere());
    if (named.isNotEmpty || !mounted) return (rows: named, hrefs: hrefs);
    final names = BookParts.named(context.words, sections);
    return (
      rows: [
        for (final (i, part) in sections.indexed)
          (
            title: switch (part['title']) {
              final String title when title.trim().isNotEmpty => title.trim(),
              _ => names[i],
            },
            depth: outlineDepth(part['depth']),
            section: i,
            offset: 0,
          ),
      ],
      hrefs: hrefs,
    );
  }

  void _showHere() {
    final row = _here.currentContext;
    if (row != null) Scrollable.ensureVisible(row, alignment: .4).ignore();
  }

  @override
  Widget build(BuildContext context) {
    final height = MediaQuery.sizeOf(context).height;
    final w = context.words;
    return SizedBox(
      height: height * .72,
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 14, 14, 8),
            child: Row(
              children: [
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(w.readerContents, 20, bold: true, lines: 1),
                  ),
                ),
                RoundTool(
                  w.commonClose,
                  Icons.close_rounded,
                  () => Navigator.pop(context),
                ),
              ],
            ),
          ),
          Expanded(
            child: Pending(
              _asked,
              (found) => _list(context, found.rows, found.hrefs),
              retry: () => setState(() => _asked = _load()),
            ),
          ),
        ],
      ),
    );
  }

  Widget _list(
    BuildContext context,
    List<OutlineEntry> rows,
    List<String> hrefs,
  ) {
    final at = outlineAt(rows, widget.section, widget.offset);
    final first = math.max(0, at - 3) * _row;
    return ListView.separated(
      controller: ScrollController(initialScrollOffset: first),
      padding: EdgeInsets.fromLTRB(
        10,
        2,
        10,
        math.max(24, MediaQuery.viewPaddingOf(context).bottom),
      ),
      itemCount: rows.length,
      separatorBuilder: (_, _) => const ContentsLine(),
      itemBuilder: (_, i) {
        final entry = rows[i], current = i == at;
        return Semantics(
          selected: current,
          child: Press(
            current
                ? '${entry.title}, ${context.words.clientCurrentChapter}'
                : entry.title,
            () => Navigator.pop(context, (
              href: hrefs[entry.section],
              offset: entry.offset,
            )),
            Container(
              key: current ? _here : null,
              constraints: const BoxConstraints(minHeight: 48),
              padding: EdgeInsetsDirectional.fromSTEB(
                14 + 18.0 * entry.depth,
                11,
                14,
                11,
              ),
              alignment: AlignmentDirectional.centerStart,
              decoration: current
                  ? ShapeDecoration(
                      color: Tones.of(context).ink.withValues(alpha: .1),
                      shape: RoundedSuperellipseBorder(
                        borderRadius: BorderRadius.circular(UiCorner.card),
                      ),
                    )
                  : null,
              child: text(
                entry.title,
                17,
                lines: 2,
                weight: current ? FontWeight.w600 : FontWeight.w400,
              ),
            ),
            radius: UiCorner.card,
            grow: false,
            feel: true,
          ),
        );
      },
    );
  }
}
