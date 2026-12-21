import 'package:flutter/material.dart';

import '../../domain/note_facts.dart';
import '../../domain/proposal/local.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../notebook_index.dart';

class NotesToolbar extends StatelessWidget {
  const NotesToolbar(
    this.index, {
    required this.create,
    required this.tool,
    required this.opening,
    required this.split,
    this.hideList = false,
    this.toggleList,
    this.inline,
    this.recent = false,
    this.showBrowser,
    this.cancelSearch,
    this.chosen,
    super.key,
  });
  static const recentWidth = 930.0;
  static const tvWidth = 980.0;
  final NotebookIndex index;
  final VoidCallback? create;
  final ValueChanged<String> tool;
  final bool opening, split, hideList, recent;
  final VoidCallback? showBrowser, cancelSearch;
  final VoidCallback? toggleList;
  final Widget? inline;
  final int? chosen;

  @override
  Widget build(BuildContext context) {
    final w = context.words, d = displayOf(context), tv = d.couch;
    final due = index.due.length;
    final total = index.catalog.entries.length;
    final shown = index.visible.length;
    final order = switch (index.order) {
      NoteOrder.recent => w.notesOrderLatestFirst,
      NoteOrder.book => w.notesOrderByBook,
      NoteOrder.chapter => w.notesOrderByChapter,
    };
    final dense = d.short || d.w < 390;
    if (cancelSearch != null) {
      return Row(
        key: const ValueKey('search notes'),
        spacing: 4,
        children: [
          Expanded(
            child: TweenAnimationBuilder<double>(
              duration: motion(context, 235),
              curve: curve,
              tween: Tween(begin: 0.0, end: 1.0),
              builder: (_, v, child) => ClipRect(
                child: Align(
                  alignment: AlignmentDirectional.centerEnd,
                  child: FractionallySizedBox(
                    widthFactor: .65 + .35 * v,
                    child: child,
                  ),
                ),
              ),
              child: inline!,
            ),
          ),
          _Options(
            index,
            tool,
            select: create != null && index.catalog.entries.any(selectable),
          ),
          ConstrainedBox(
            constraints: BoxConstraints(maxWidth: d.w * .24),
            child: action(
              w.commonCancel,
              null,
              cancelSearch!,
              flat: true,
              size: 44,
              tint: GlassSurface.selection(context),
            ),
          ),
        ],
      );
    }
    if (recent) {
      if (d.readerChrome) {
        return Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: recentWidth),
            child: Row(
              children: [
                Expanded(
                  child: Semantics(
                    header: true,
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        child: text(
                          w.notesRecentTitle,
                          24,
                          bold: true,
                          tracking: -.65,
                          lines: 1,
                        ),
                      ),
                    ),
                  ),
                ),
                if (due > 0)
                  ConstrainedBox(
                    constraints: BoxConstraints(maxWidth: d.w * .24),
                    child: action(
                      w.notesDueCount(due, due),
                      null,
                      () => tool('review'),
                      size: 44,
                    ),
                  ),
                if (showBrowser != null)
                  Tooltip(
                    message: w.notesSearch,
                    child: circle(
                      w.notesSearch,
                      Icons.search,
                      showBrowser!,
                      flat: true,
                    ),
                  ),
                _Options(
                  index,
                  tool,
                  select:
                      create != null && index.catalog.entries.any(selectable),
                ),
              ],
            ),
          ),
        );
      }
      return Center(
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: tv ? tvWidth : double.infinity),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.end,
            spacing: 8,
            children: [
              if (tv)
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      w.notesRecentTitle,
                      36,
                      bold: true,
                      tracking: -.65,
                      lines: 1,
                    ),
                  ),
                ),
              if (due > 0)
                Flexible(
                  child: action(
                    w.notesDueCount(due, due),
                    Icons.check_circle_outline,
                    () => tool('review'),
                    tv: tv,
                  ),
                ),
              if (showBrowser != null)
                circle(
                  w.notesSearch,
                  Icons.search,
                  showBrowser!,
                  size: tv ? 66 : 44,
                ),
              if (create != null && index.catalog.entries.any(selectable))
                circle(w.notesSelect, Icons.check, () => tool('select')),
              _Options(index, tool),
              if (create != null)
                circle(w.notesNewNote, Icons.edit_square, create!),
            ],
          ),
        ),
      );
    }
    if (chosen case final int count) {
      if (d.readerChrome) {
        return Row(
          spacing: 6,
          children: [
            Expanded(
              child: Semantics(
                liveRegion: true,
                child: text(
                  count == 0
                      ? w.notesSelect
                      : w.notesSelectedCount(count, count),
                  17,
                  bold: true,
                  lines: 1,
                ),
              ),
            ),
            if (count > 0)
              Expanded(
                flex: 2,
                child: Align(
                  alignment: AlignmentDirectional.centerEnd,
                  child: action(
                    w.notesSuggestFor(count),
                    Icons.auto_awesome_outlined,
                    () => tool('suggest'),
                    primary: true,
                    size: 44,
                  ),
                ),
              ),
            circle(
              w.notesStopSelecting,
              Icons.close,
              () => tool('stop'),
              flat: true,
            ),
          ],
        );
      }

      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 5,
        children: [
          Row(
            spacing: 6,
            children: [
              if (due > 0)
                action(
                  w.notesDueCount(due, due),
                  null,
                  () => tool('review'),
                  size: 44,
                ),
              Expanded(
                child: Text(
                  count == 0
                      ? w.notesChooseToSuggest
                      : w.notesSelectedCount(count, count),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              if (count == 0)
                Flexible(
                  flex: 2,
                  child: FilledButton(
                    onPressed: null,
                    child: Text(
                      w.notesSuggestChanges,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                )
              else
                Flexible(
                  flex: 2,
                  child: action(
                    w.notesSuggestFor(count),
                    Icons.auto_awesome_outlined,
                    () => tool('suggest'),
                    primary: true,
                    size: 44,
                  ),
                ),
              circle(w.notesStopSelecting, Icons.close, () => tool('stop')),
            ],
          ),
          ?inline,
        ],
      );
    }
    return Row(
      spacing: tv
          ? 18
          : dense
          ? 4
          : 10,
      children: [
        if (showBrowser != null &&
            !d.short &&
            !index.filtering &&
            index.order == NoteOrder.recent)
          circle(w.notesRecentTitle, Icons.history, showBrowser!, flat: true),
        if (toggleList != null)
          IconButton(
            tooltip: hideList ? w.clientShowNotes : w.clientHideNotes,
            onPressed: toggleList,
            icon: const WpGlyph(Icons.view_sidebar_outlined),
          ),
        if (!d.short)
          Expanded(
            child: total == 0
                ? const SizedBox.shrink()
                : text(
                    total != shown
                        ? w.notesEntriesShown(total, shown, total)
                        : d.readerChrome
                        ? w.notesEntriesCount(total, total)
                        : '${w.notesEntriesCount(total, total)}  ·  $order',
                    tv ? 23 : 15,
                    color: muted,
                    lines: 1,
                  ),
          ),
        if (inline != null) Expanded(flex: 2, child: inline!),
        if (index.loading || opening)
          const SizedBox.square(
            dimension: 16,
            child: CircularProgressIndicator(strokeWidth: 2),
          ),
        if (due > 0)
          ConstrainedBox(
            constraints: BoxConstraints(maxWidth: d.w * (split ? .28 : .26)),
            child: action(
              split ? w.notesReviewDue(due) : w.notesDueCount(due, due),
              split ? Icons.check_circle_outline : null,
              () => tool('review'),
              tv: tv,
              size: tv ? 64 : 44,
            ),
          )
        else if (shown > 0)
          if (split)
            action(
              w.notesReview,
              Icons.auto_awesome_outlined,
              () => tool('practice'),
              tv: tv,
              size: tv ? 64 : 44,
            )
          else
            circle(
              w.notesReviewNotes,
              Icons.auto_awesome_outlined,
              () => tool('practice'),
            ),
        _Options(index, tool),
        if (create != null && index.catalog.entries.any(selectable))
          circle(w.notesSelect, Icons.check, () => tool('select')),
        if (create != null && !d.readerChrome)
          if (split)
            action(w.notesNewNote, Icons.add, create!, primary: true, size: 44)
          else
            circle(w.notesNewNote, Icons.add, create!, primary: true),
      ],
    );
  }
}

class _Options extends StatelessWidget {
  const _Options(this.index, this.tool, {this.select = false});
  final bool select;
  final NotebookIndex index;
  final ValueChanged<String> tool;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tv = displayOf(context).couch;
    final prefs = StyleScope.of(context)?.settings.chrome;
    final compact = prefs?.enabled('compactNotes', fallback: false) == true;
    final connections = prefs?.enabled('connections') ?? true;
    final layout = <GlassMenuItem<String>?>[
      for (final order in NoteOrder.values)
        GlassMenuItem(
          order.name,
          switch (order) {
            NoteOrder.recent => w.notesOrderLatestFirst,
            NoteOrder.book => w.notesOrderByBook,
            NoteOrder.chapter => w.notesOrderByChapter,
          },
          switch (order) {
            NoteOrder.recent => Icons.history,
            NoteOrder.book => Icons.menu_book_outlined,
            NoteOrder.chapter => Icons.list,
          },
          checked: index.order == order,
        ),
      null,
      GlassMenuItem(
        'compactNotes',
        w.notesCompact,
        Icons.view_headline,
        checked: compact,
      ),
      GlassMenuItem(
        'connections',
        w.notesRelated,
        Icons.link,
        checked: connections,
      ),
    ];
    final options = <GlassMenuItem<String>?>[
      if (select)
        GlassMenuItem('select', w.notesSelect, Icons.check_circle_outline),
      GlassMenuItem('review', w.clientReviewCards, Icons.style_outlined),
      if (index.visible.isNotEmpty)
        GlassMenuItem(
          'practice',
          w.notesPracticeAll,
          Icons.auto_awesome_outlined,
        ),
      null,
      if (displayOf(context).readerChrome)
        GlassMenuItem.submenu(w.settingsDisplay, Icons.tune, layout)
      else
        ...layout,
      GlassMenuItem('reload', w.notesRefresh, Icons.refresh),
      if (!index.repository.api.isDisplay) ...[
        null,
        if (index.source == null || index.exportBook != null)
          GlassMenuItem(
            'export',
            index.source == null ? w.notesExportAll : w.notesExportBook,
            Icons.ios_share,
          ),
        GlassMenuItem('drafts', w.clientFromYourTV, Icons.tv),
      ],
    ];
    if (displayOf(context).readerChrome) {
      return Tooltip(
        message: w.clientNotebookTools,
        child: circle(w.clientNotebookTools, Icons.more_horiz, () async {
          final value = await showGlassMenu<String>(
            context,
            dismiss: w.commonClose,
            items: options,
          );
          if (context.mounted && value != null) tool(value);
        }, flat: true),
      );
    }
    return DecoratedBox(
      decoration: pane(),
      child: PopupMenuButton<String>(
        tooltip: w.clientNotebookTools,
        iconSize: tv ? 34 : 22,
        onSelected: tool,
        icon: const WpGlyph(Icons.more_horiz),
        itemBuilder: (_) => [
          for (final item in options)
            if (item == null)
              const PopupMenuDivider()
            else if (item.checked != null)
              CheckedPopupMenuItem(
                checked: item.checked!,
                value: item.value,
                child: Text(item.label),
              )
            else
              PopupMenuItem(value: item.value, child: Text(item.label)),
        ],
      ),
    );
  }
}
