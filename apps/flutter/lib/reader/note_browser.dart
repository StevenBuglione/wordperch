import 'i18n/language.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../kit.dart';
import 'components.dart';
import 'note_list.dart';
import 'notebook_index.dart';

class NoteBrowser extends StatelessWidget {
  const NoteBrowser({
    required this.index,
    required this.search,
    required this.display,
    required this.opening,
    required this.split,
    required this.focus,
    required this.hide,
    required this.open,
    required this.peek,
    required this.tool,
    super.key,
  });
  final NotebookIndex index;
  final TextEditingController search;
  final bool display, opening, split;
  final Json? focus;
  final VoidCallback hide;
  final ValueChanged<Json> open, peek;
  final ValueChanged<String> tool;
  Future<void> filters(BuildContext context) async {
    unawaited(index.load(all: true));
    await showPanel<void>(
      context,
      ListenableBuilder(
        listenable: index,
        builder: (c, _) {
          void choose(NoteFilter filter, String? book) {
            index.narrow(filter, book);
            Navigator.pop(c);
          }

          return Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              text(context.words.notesShow, 22, bold: true),
              gap(12),
              for (final item in NoteFilter.values)
                ListTile(
                  title: Text(item.label),
                  selected: index.filter == item,
                  trailing: item == index.filter
                      ? const Icon(Icons.check)
                      : null,
                  onTap: () => choose(item, index.book),
                ),
              const Divider(),
              ListTile(
                title: Text(context.words.notesAllBooks),
                selected: index.book == null,
                onTap: () => choose(index.filter, null),
              ),
              for (final book in index.books)
                ListTile(
                  title: Text(book),
                  selected: index.book == book,
                  onTap: () => choose(index.filter, book),
                ),
              if (index.loading) const LinearProgressIndicator(),
            ],
          );
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(
              child: text(
                context.words.appTabNotes,
                tv
                    ? 48
                    : d.mobile
                    ? 31
                    : 33,
                book: true,
                lines: 1,
              ),
            ),
            if (index.loading || opening)
              const SizedBox.square(
                dimension: 18,
                child: CircularProgressIndicator(strokeWidth: 2),
              ),
            PopupMenuButton<String>(
              tooltip: context.words.clientNotebookTools,
              onSelected: tool,
              itemBuilder: (_) => [
                PopupMenuItem(
                  value: 'review',
                  child: Text(context.words.clientReviewCards),
                ),
                if (!display) ...[
                  if (index.book == null || index.exportBook != null)
                    PopupMenuItem(
                      value: 'export',
                      child: Text(
                        index.book == null
                            ? context.words.notesExportAll
                            : context.words.notesExportBook,
                      ),
                    ),
                  PopupMenuItem(
                    value: 'drafts',
                    child: Text(context.words.clientFromYourTV),
                  ),
                  PopupMenuItem(
                    value: 'suggestions',
                    child: Text(context.words.clientSuggestions),
                  ),
                ],
              ],
            ),
            if (split && !tv)
              IconButton(
                tooltip: context.words.clientHideNotes,
                onPressed: hide,
                icon: const Icon(Icons.view_sidebar_outlined),
              ),
          ],
        ),
        gap(14),
        TextField(
          controller: search,
          onChanged: index.query,
          style: type(tv ? 24 : 16, color: Tones.of(context).ink),
          decoration: InputDecoration(
            hintText: context.words.clientSearchNotes,
            prefixIcon: const Icon(Icons.search),
            suffixIcon: IconButton(
              icon: const Icon(Icons.tune),
              tooltip: context.words.clientFilterNotes,
              onPressed: () => filters(context),
            ),
          ),
        ),
        gap(10),
        if (index.book != null || index.filter != NoteFilter.all)
          TextButton.icon(
            icon: const Icon(Icons.close),
            onPressed: () => index.narrow(NoteFilter.all, null),
            label: text(
              [?index.book, index.filter.label].join('  ·  '),
              14,
              lines: 1,
            ),
          ),
        Expanded(
          child: NoteList(
            index,
            open,
            selected: split ? focus : null,
            compact: split,
            onHover: tv ? peek : null,
          ),
        ),
      ],
    );
  }
}
