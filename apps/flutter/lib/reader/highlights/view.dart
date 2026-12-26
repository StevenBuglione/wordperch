import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/highlights.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../rereads.dart';
import 'export.dart';
import 'filters.dart';
import 'index.dart';
import 'passage.dart';

class HighlightView extends StatefulWidget {
  const HighlightView(this.session, this.open, {super.key});
  final LibrarySession session;
  final Future<void> Function(Json) open;
  @override
  State<HighlightView> createState() => HighlightViewState();
}

class HighlightViewState extends State<HighlightView>
    with Rereads<HighlightView> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => reload();

  final search = TextEditingController();
  final scroll = ScrollController();
  late final index = HighlightIndex(Highlights(widget.session.api));
  bool opening = false;

  @override
  void initState() {
    super.initState();
    index.addListener(changed);
    scroll.addListener(extend);
    reload();
  }

  void reload() {
    if (!opening) unawaited(index.renew());
  }

  void changed() {
    if (index.loading && index.next == null && scroll.hasClients) {
      scroll.jumpTo(0);
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) extend();
    });
  }

  void extend() {
    if (index.error != null ||
        index.loading ||
        index.next == null ||
        !scroll.hasClients) {
      return;
    }
    if (scroll.position.extentAfter < 650) unawaited(index.more());
  }

  bool clear() {
    if (!index.filtered) return false;
    search.clear();
    FocusManager.instance.primaryFocus?.unfocus();
    index.clear();
    return true;
  }

  Future<void> open(Json row) async {
    if (opening) return;
    opening = true;
    try {
      await widget.open(row);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      opening = false;
    }
  }

  @override
  void dispose() {
    scroll.dispose();
    search.dispose();
    index.dispose();
    super.dispose();
  }

  String summary(BuildContext context) {
    final words = context.words;
    final count = index.total;
    if (count == null) return words.notesHighlightsEverywhere;
    if (count == 0) {
      return index.filtered
          ? words.thinkingNoMatches
          : words.notesHighlightsNone;
    }
    if (index.filtered) return highlightCount(words, count, matching: true);
    final marked = highlightCount(words, count);
    final books = index.books.length;
    return books == 1
        ? words.notesHighlightsOneBook(marked)
        : words.notesHighlightsManyBooks(marked, books);
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch;
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: tv ? 1500 : 980),
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: d.mobile ? 20 : 32),
          child: ListenableBuilder(
            listenable: index,
            builder: (c, _) {
              final count = index.total ?? 0;
              final empty = index.rows.isEmpty;
              final top = PageTop.of(context);
              return ReachTop(
                heading: top?.heading,
                held: top?.held,
                (context, status) => CustomScrollView(
                  controller: scroll,
                  clipBehavior: top == null ? Clip.hardEdge : Clip.none,
                  slivers: [
                    ...?top?.slivers(status),
                    SliverToBoxAdapter(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Row(
                            children: [
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    if (!d.panelLayout &&
                                        PhoneChrome.accountOf(context) == null)
                                      text(
                                        context.words.settingsHighlights,
                                        tv
                                            ? 54
                                            : d.mobile
                                            ? 34
                                            : 36,
                                        bold: true,
                                        lines: 1,
                                      ),
                                    text(
                                      summary(context),
                                      tv ? 24 : 14,
                                      color: muted,
                                      lines: 1,
                                      phone: PhoneText.note,
                                    ),
                                  ],
                                ),
                              ),
                              if (!tv &&
                                  !widget.session.api.isDisplay &&
                                  count > 0)
                                IconButton(
                                  constraints: const BoxConstraints(
                                    minWidth: 44,
                                    minHeight: 44,
                                  ),
                                  visualDensity: VisualDensity.standard,
                                  tooltip:
                                      context.words.notesHighlightsExportLabel,
                                  onPressed: () => showPanel<void>(
                                    context,
                                    ExportHighlights(
                                      index.repo,
                                      index.filter,
                                      count,
                                    ),
                                  ),
                                  icon: const WpGlyph(Icons.share_outlined),
                                ),
                            ],
                          ),
                          gap(12),
                          TextField(
                            controller: search,
                            onChanged: index.search,
                            style: TextStyle(
                              fontSize: tv ? 24 : onPhone(context, 17, 16),
                            ),
                            decoration: InputDecoration(
                              hintText: d.mobile
                                  ? null
                                  : context.words.notesHighlightsSearch,
                              hint: d.mobile
                                  ? searchPrompt(
                                      context,
                                      width: d.w - 112,
                                      size: 17,
                                      full: context.words.notesHighlightsSearch,
                                      short: context.words.appTabSearch,
                                    )
                                  : null,
                              prefixIcon: const WpGlyph(Icons.search),
                              suffixIcon: search.text.isEmpty
                                  ? null
                                  : IconButton(
                                      tooltip: context.words.notesClearSearch,
                                      onPressed: () {
                                        search.clear();
                                        index.search('');
                                      },
                                      icon: const WpGlyph(Icons.close),
                                    ),
                            ),
                          ),
                          gap(8),
                          HighlightFilters(index, clear),
                          gap(8),
                        ],
                      ),
                    ),
                    SliverList.builder(
                      itemCount: index.rows.length,
                      itemBuilder: (c, i) {
                        final row = index.rows[i];
                        return Passage(
                          row,
                          (tag) {
                            index.tag = tag;
                            index.reset();
                          },
                          row['href'] != null ? () => open(row) : null,
                          autofocus: tv && i == 0 && !search.selection.isValid,
                          key: ValueKey(row['id']),
                        );
                      },
                    ),
                    SliverToBoxAdapter(
                      child: Padding(
                        padding: EdgeInsets.only(
                          top: 16,
                          bottom: 52 + PhoneChrome.clearanceOf(context),
                        ),
                        child: Column(
                          children: [
                            if (index.loading)
                              const LinearProgressIndicator()
                            else if (index.error != null) ...[
                              Text(humanError(index.error!)),
                              TextButton(
                                onPressed: empty ? reload : index.more,
                                child: Text(context.words.commonTryAgain),
                              ),
                            ] else if (empty) ...[
                              text(
                                index.filtered
                                    ? context.words.notesHighlightsNoMatchTitle
                                    : context.words.notesHighlightsEmptyTitle,
                                tv ? 30 : 20,
                                bold: true,
                              ),
                              gap(12),
                              text(
                                index.filtered
                                    ? context.words.notesHighlightsNoMatch
                                    : tv
                                    ? context.words.notesHighlightsEmptyTv
                                    : context.words.notesHighlightsEmpty,
                                tv ? 23 : 16,
                                color: muted,
                                align: TextAlign.center,
                                phone: PhoneText.second,
                              ),
                              if (index.filtered)
                                TextButton(
                                  onPressed: clear,
                                  child: Text(context.words.notesShowAll),
                                ),
                            ],
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}
