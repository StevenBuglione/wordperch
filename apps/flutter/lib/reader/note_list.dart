import 'i18n/language.dart';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../domain/study_entry.dart';
import '../kit.dart';
import 'components.dart';
import 'notebook_index.dart';

class NoteList extends StatelessWidget {
  const NoteList(
    this.index,
    this.open, {
    this.selected,
    this.compact = false,
    this.onHover,
    super.key,
  });
  final NotebookIndex index;
  final ValueChanged<Json> open;
  final ValueChanged<Json>? onHover;
  final Json? selected;
  final bool compact;
  @override
  Widget build(BuildContext context) {
    final list = index.visible;
    final tv = displayOf(context).couch;
    return ListView.builder(
      key: PageStorageKey(('notes', compact, index.book, index.filter)),
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      itemCount: list.length + 1,
      itemBuilder: (c, i) {
        if (i == list.length) {
          if (index.loading) {
            return const Center(
              child: Padding(
                padding: EdgeInsets.all(16),
                child: CircularProgressIndicator.adaptive(),
              ),
            );
          }
          if (index.error != null) {
            return Notice(humanError(index.error!), retry: index.load);
          }
          if (index.more) {
            return action(
              context.words.clientLoadMore,
              Icons.expand_more,
              index.load,
              tv: tv,
            );
          }
          return list.isEmpty
              ? Notice(
                  index.filtering
                      ? context.words.clientNoMatchingNotes
                      : context.words.clientSelectAPassageWhileReadingToKeep,
                )
              : gap(32);
        }
        final n = list[i],
            book = n['bookTitle'] as String,
            title = n['title'] as String;
        final entry = StudyEntry.parse(n['body'] as String);
        final excerpt = entry.front.isEmpty
            ? n['quote'] as String? ?? title
            : entry.front;
        final hint =
            index.repository.notes.queue?.conflict(n['id'] as String) != null
            ? 'Needs a choice'
            : n['placement'] == 'review'
            ? 'Review passage'
            : index.isDue(n)
            ? 'Due'
            : entry.format != EntryFormat.note
            ? entry.format.label
            : null;
        return Padding(
          padding: const EdgeInsets.only(bottom: 6),
          child: Focus(
            canRequestFocus: false,
            onFocusChange: (focus) {
              if (focus) onHover?.call(n);
            },
            child: Press(
              '$title $book',
              () => open(n),
              Container(
                padding: EdgeInsets.all(tv ? 24 : 15),
                decoration: pane(
                  radius: 18,
                  fill: selected?['id'] == n['id']
                      ? Tones.of(context).surface(context)
                      : Colors.transparent,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: text(
                            book,
                            tv ? 24 : 14,
                            color: gold,
                            lines: 1,
                          ),
                        ),
                        if (hint != null) ...[
                          gap(8),
                          text(hint, tv ? 21 : 12, color: muted),
                        ],
                      ],
                    ),
                    gap(7),
                    text(
                      excerpt,
                      tv
                          ? 29
                          : compact
                          ? 17
                          : 20,
                      lines: compact ? 2 : 3,
                      book: n['kind'] == 'highlight',
                      height: 1.36,
                    ),
                    gap(9),
                    text(title, tv ? 20 : 14, color: muted, lines: 1),
                  ],
                ),
              ),
              radius: 18,
            ),
          ),
        );
      },
    );
  }
}

class NotePreview extends StatelessWidget {
  const NotePreview(this.item, {this.open, this.review, super.key});
  final Json item;
  final VoidCallback? open, review;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final entry = StudyEntry.parse(item['body'] as String);
    return ListView(
      key: ValueKey(item['id']),
      padding: EdgeInsets.symmetric(horizontal: tv ? 52 : 28, vertical: 28),
      children: [
        text(
          '${item["bookTitle"]}   ·   ${item["title"]}',
          tv ? 27 : 16,
          color: gold,
          lines: 3,
        ),
        gap(tv ? 42 : 30),
        if (entry.format != EntryFormat.note) ...[
          text(entry.format.label, tv ? 23 : 15, color: muted, bold: true),
          gap(12),
          SelectableText(
            entry.front,
            style: type(
              tv ? 56 : 38,
              book: true,
              height: 1.16,
              color: Tones.of(context).ink,
            ),
          ),
          gap(22),
          SelectableText(
            entry.back,
            style: type(
              tv ? 33 : 22,
              height: 1.54,
              color: Tones.of(context).ink,
            ),
          ),
        ] else if (entry.front.trim().isNotEmpty)
          SelectableText(
            entry.front,
            style: type(
              tv ? 38 : 24,
              height: 1.48,
              color: Tones.of(context).ink,
            ),
          ),
        if (item['quote'] case final String quote) ...[
          gap(32),
          Container(
            padding: const EdgeInsets.only(left: 19),
            decoration: BoxDecoration(
              border: Border(
                left: BorderSide(color: Tones.of(context).accent, width: 2),
              ),
            ),
            child: SelectableText(
              '“$quote”',
              style: type(
                tv ? 31 : 21,
                book: true,
                color: Tones.of(context).secondary,
                height: 1.44,
              ),
            ),
          ),
        ],
        if (open != null || review != null) ...[
          gap(34),
          Wrap(
            spacing: 14,
            runSpacing: 12,
            children: [
              if (review != null)
                action(
                  context.words.clientReviewCards,
                  Icons.style_outlined,
                  review!,
                  primary: true,
                  tv: tv,
                ),
              if (open != null)
                action(
                  item['placement'] == 'review'
                      ? context.words.clientReviewPassage
                      : context.words.notesEditNote,
                  Icons.edit_outlined,
                  open!,
                  primary: review == null,
                ),
            ],
          ),
        ],
      ],
    );
  }
}
