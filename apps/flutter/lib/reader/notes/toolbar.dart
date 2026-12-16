import '../../domain/proposal/local.dart';
import 'package:flutter/material.dart';
import '../../domain/note_facts.dart';
import '../../kit.dart';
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
    this.inline,
    this.chosen,
    super.key,
  });
  final NotebookIndex index;
  final VoidCallback? create;
  final ValueChanged<String> tool;
  final bool opening, split;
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
    if (chosen case final int count) {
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
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Semantics(
                container: true,
                header: true,
                child: text(
                  w.notesTitle,
                  tv
                      ? 54
                      : d.short
                      ? 26
                      : d.mobile
                      ? 34
                      : 40,
                  bold: true,
                  lines: 1,
                ),
              ),
              if (!d.short && total > 0)
                text(
                  total == shown
                      ? '${w.notesEntriesCount(total, total)}  ·  $order'
                      : w.notesEntriesShown(total, shown, total),
                  tv ? 23 : 14,
                  color: muted,
                  lines: 1,
                ),
            ],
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
        if (create != null)
          if (split)
            action(w.notesNewNote, Icons.add, create!, primary: true, size: 44)
          else
            circle(w.notesNewNote, Icons.add, create!, primary: true),
      ],
    );
  }
}

class _Options extends StatelessWidget {
  const _Options(this.index, this.tool);
  final NotebookIndex index;
  final ValueChanged<String> tool;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tv = displayOf(context).couch;
    final prefs = StyleScope.of(context)?.settings.chrome;
    final compact = prefs?.enabled('compactNotes', fallback: false) == true;
    final connections = prefs?.enabled('connections') ?? true;
    return DecoratedBox(
      decoration: pane(),
      child: PopupMenuButton<String>(
        tooltip: w.clientNotebookTools,
        iconSize: tv ? 34 : 22,
        onSelected: tool,
        icon: const Icon(Icons.more_horiz),
        itemBuilder: (_) => [
          PopupMenuItem(value: 'review', child: Text(w.clientReviewCards)),
          if (index.visible.isNotEmpty)
            PopupMenuItem(value: 'practice', child: Text(w.notesPracticeAll)),
          const PopupMenuDivider(),
          for (final order in NoteOrder.values)
            CheckedPopupMenuItem(
              checked: index.order == order,
              value: order.name,
              child: Text(switch (order) {
                NoteOrder.recent => w.notesOrderLatestFirst,
                NoteOrder.book => w.notesOrderByBook,
                NoteOrder.chapter => w.notesOrderByChapter,
              }),
            ),
          const PopupMenuDivider(),
          CheckedPopupMenuItem(
            checked: compact,
            value: 'compactNotes',
            child: Text(w.notesCompact),
          ),
          CheckedPopupMenuItem(
            checked: connections,
            value: 'connections',
            child: Text(w.notesRelated),
          ),
          PopupMenuItem(value: 'reload', child: Text(w.notesRefresh)),
          if (!index.repository.api.isDisplay) ...[
            if (index.source == null || index.exportBook != null)
              PopupMenuItem(
                value: 'export',
                child: Text(
                  index.source == null ? w.notesExportAll : w.notesExportBook,
                ),
              ),
            PopupMenuItem(value: 'drafts', child: Text(w.clientFromYourTV)),
            PopupMenuItem(
              value: 'suggestions',
              child: Text(w.clientSuggestions),
            ),
          ],
        ],
      ),
    );
  }
}
