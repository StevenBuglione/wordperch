import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/reader_lookup.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/hint_ink.dart';
import '../ui/reader_sheet.dart';
import '../ui/wp_glyph.dart';
import 'book_search.dart';
import 'chapter_name.dart';
import 'contents/panel.dart';
import 'contents/rows.dart';
import 'i18n/language.dart';
import 'reading_session.dart';
import 'themes/controls.dart';

Future<BookHit?> showFindSheet(
  BuildContext context,
  ReadingSession r,
  BookSearch search,
) {
  final window = MediaQuery.sizeOf(
    Navigator.of(context, rootNavigator: true).context,
  ).width;
  final taken = displayOf(context).roomy
      ? math.max(0.0, window - MediaQuery.sizeOf(context).width)
      : 0.0;
  return showReaderSheet<BookHit>(
    context: context,
    backgroundColor: Colors.transparent,
    barrierColor: const Color(0x52000000),
    constraints: BoxConstraints(maxWidth: _widest + taken),
    builder: (_) => taken > 0
        ? _OverPage(taken, FindSheet(r, search))
        : FindSheet(r, search),
  );
}

const _widest = 540.0;

class _OverPage extends StatelessWidget {
  const _OverPage(this.taken, this.child);
  final double taken;
  final Widget child;

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      PositionedDirectional(
        top: 0,
        bottom: 0,
        end: 0,
        width: taken,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          excludeFromSemantics: true,
          onTap: () => Navigator.maybePop(context),
        ),
      ),
      Padding(
        padding: EdgeInsetsDirectional.only(end: taken),
        child: child,
      ),
    ],
  );
}

class FindSheet extends StatefulWidget {
  const FindSheet(this.r, this.search, {super.key});
  final ReadingSession r;
  final BookSearch search;

  @override
  State<FindSheet> createState() => _FindSheetState();
}

class _FindSheetState extends State<FindSheet> {
  final _focus = FocusNode();

  ReadingSession get r => widget.r;
  BookSearch get search => widget.search;

  @override
  void dispose() {
    _focus.dispose();
    search.dispose();
    super.dispose();
  }

  void _clear() {
    search.field.clear();
    _focus.requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    final view = MediaQuery.sizeOf(context).height;
    final top = view < 500
        ? 24.0
        : math.max(MediaQuery.viewPaddingOf(context).top + 12, view * .1);
    return ReadingPanel(
      r,
      height: view - top - 12,
      child: ListenableBuilder(
        listenable: Listenable.merge([search, r.numbered]),
        builder: (context, _) => Column(
          children: [
            _heading(context),
            Expanded(child: _found(context)),
          ],
        ),
      ),
    );
  }

  double _covered(BuildContext context) =>
      math.max(0, MediaQuery.viewInsetsOf(context).bottom - 8);

  Widget _heading(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(14, 14, 10, 8),
    child: Row(
      spacing: 6,
      children: [
        Expanded(child: _query(context)),
        RoundTool(
          context.words.clientCloseSearch,
          Icons.close_rounded,
          () => Navigator.pop(context),
        ),
      ],
    ),
  );

  Widget _query(BuildContext context) {
    final w = context.words, ink = Tones.of(context).ink;
    return GestureDetector(
      onTap: _focus.requestFocus,
      child: Container(
        constraints: const BoxConstraints(minHeight: 44),
        decoration: ShapeDecoration(
          color: themeFill(context),
          shape: const StadiumBorder(),
        ),
        child: Row(
          children: [
            SizedBox(
              width: 44,
              child: Center(child: WpGlyph(Icons.search, size: 20, color: ink)),
            ),
            Expanded(
              child: MediaQuery.withClampedTextScaling(
                maxScaleFactor: 1.4,
                child: TextField(
                  controller: search.field,
                  focusNode: _focus,
                  autofocus: search.initial.isEmpty,
                  autocorrect: false,
                  textInputAction: TextInputAction.search,
                  inputFormatters: [LengthLimitingTextInputFormatter(100)],
                  style: type(17, color: ink, tracking: -.2),
                  onSubmitted: (_) => _focus.unfocus(),
                  decoration: InputDecoration(
                    isCollapsed: true,
                    filled: false,
                    border: InputBorder.none,
                    hintText: w.clientFindInBook,
                    hintStyle: type(17, color: hintInk(context), tracking: -.2),
                  ),
                ),
              ),
            ),
            if (search.field.text.isEmpty)
              const SizedBox(width: 14)
            else
              Press(
                w.notesClearSearch,
                _clear,
                SizedBox.square(
                  dimension: 44,
                  child: Center(
                    child: WpGlyph(
                      Icons.cancel,
                      size: 19,
                      color: Tones.of(context).secondary,
                    ),
                  ),
                ),
                grow: false,
              ),
          ],
        ),
      ),
    );
  }

  Widget _found(BuildContext context) {
    final w = context.words, hits = search.hits;
    if (hits.isEmpty && search.error == null && !search.busy) {
      return _nothing(
        search.asked
            ? ContentsEmpty(
                Icons.search,
                w.thinkingNoMatches,
                w.readerFindNone(search.words),
              )
            : ContentsEmpty(Icons.search, w.readerFindRead, w.readerFindHint),
      );
    }
    return ListView.separated(
      padding: EdgeInsets.fromLTRB(
        10,
        0,
        10,
        _covered(context) +
            math.max(24, MediaQuery.viewPaddingOf(context).bottom),
      ),
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      itemCount: hits.length + 1,
      separatorBuilder: (_, i) =>
          i == 0 ? const SizedBox.shrink() : const ContentsLine(),
      itemBuilder: (context, i) =>
          i == 0 ? _said(context) : _passage(context, hits[i - 1]),
    );
  }

  Widget _nothing(Widget words) => LayoutBuilder(
    builder: (context, room) => SingleChildScrollView(
      padding: EdgeInsets.only(bottom: _covered(context)),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          minHeight: math.max(0, room.maxHeight - _covered(context)),
        ),
        child: Semantics(liveRegion: true, child: words),
      ),
    ),
  );

  Widget _said(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(contentsInset, 4, contentsInset, 6),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          liveRegion: true,
          child: text(
            search.said(context.words),
            15,
            color: Tones.of(context).secondary,
          ),
        ),
        if (search.error != null)
          TextButton(
            onPressed: search.again,
            child: Text(context.words.commonTryAgain),
          ),
      ],
    ),
  );

  Widget _passage(BuildContext context, BookHit hit) {
    final tone = Tones.of(context), found = hit.text;
    final chapter =
        chapterLine(context.words, r, (hit.chapter, hit.offset)) ??
        context.words.libraryChapter(hit.chapter + 1);
    final page = r.numbered.pageOf(hit.chapter, hit.offset)?.toString();
    return Press(
      [
        '${found.before}${found.match}${found.after}',
        chapter,
        ?page,
      ].join(', '),
      () => Navigator.pop(context, hit),
      Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: contentsInset,
          vertical: 13,
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text.rich(
                    TextSpan(
                      text: found.before,
                      children: [
                        TextSpan(
                          text: found.match,
                          style: TextStyle(
                            color: tone.ink,
                            fontWeight: FontWeight.w700,
                          ),
                        ),
                        TextSpan(text: found.after),
                      ],
                    ),
                    style: type(
                      17,
                      book: true,
                      height: 1.32,
                      color: tone.ink.withValues(alpha: .74),
                    ),
                  ),
                  gap(6),
                  text(chapter, 13, lines: 1, color: tone.secondary),
                ],
              ),
            ),
            if (page != null) ContentsNumber(page),
          ],
        ),
      ),
      radius: UiCorner.card,
      grow: false,
    );
  }
}
