import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';
import '../data/api.dart';
import '../data/notebook.dart';
import '../kit.dart';
import 'components.dart';
import 'note_history.dart';

class NoteSuggestions extends StatefulWidget {
  const NoteSuggestions(this.repository, {this.book, super.key});
  final Notebook repository;
  final String? book;
  @override
  State<NoteSuggestions> createState() => _NoteSuggestions();
}

class _NoteSuggestions extends State<NoteSuggestions> {
  late var suggestions = load();
  final operations = <String, String>{};
  bool busy = false;
  Future<List<Json>> load() => widget.book == null
      ? widget.repository.suggestions()
      : widget.repository.placements(widget.book!);
  void refresh() => setState(() {
    suggestions = load();
  });
  Future<void> apply(Json entry, bool accept) async {
    if (busy) return;
    final placing = widget.book != null;
    final id = (placing ? (entry['note'] as Json) : entry)['id'] as String;
    if (accept &&
        entry['other'] != null &&
        !await confirmNote(
          context,
          'Merge these notes?',
          'The new version will include both notes.',
          'Merge',
        )) {
      return;
    }
    if (!mounted) return;
    setState(() => busy = true);
    try {
      if (placing) {
        await widget.repository.place(
          id,
          accept ? entry['spot'] as Json : null,
        );
      } else if (accept) {
        final result = await widget.repository.accept([
          id,
        ], operations.putIfAbsent(id, () => const Uuid().v4()));
        if (mounted && (result['stale'] as List? ?? []).isNotEmpty) {
          toast(
            context,
            'The original note changed. Review the latest version.',
          );
        }
      } else {
        await widget.repository.skip(id);
      }
      if (mounted) refresh();
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final placing = widget.book != null;
    return Subpage(
      placing ? 'Review passages' : 'Suggestions',
      Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 790),
          child: Pending(suggestions, (items) {
            if (items.isEmpty) {
              return Notice(
                placing
                    ? 'No passages need review.'
                    : 'No suggestions right now.',
              );
            }
            return ListView.separated(
              itemCount: items.length,
              padding: const EdgeInsets.all(22),
              separatorBuilder: (_, _) => const Divider(height: 40),
              itemBuilder: (c, i) {
                final item = items[i],
                    before = item['note'] as Json,
                    spot = item['spot'] as Json?;
                final next = placing
                    ? (spot?['text'])
                    : (item['after'] as Json)['body'];
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      item['reason'] as String? ?? 'The book changed',
                      18,
                      bold: true,
                      lines: 6,
                    ),
                    gap(16),
                    text(
                      (placing ? before['quote'] : before['body']) as String,
                      18,
                      lines: 200,
                      color: muted,
                      height: 1.52,
                    ),
                    if (item['other'] case final Json other) ...[
                      gap(10),
                      text(
                        other['body'] as String,
                        18,
                        color: muted,
                        lines: 200,
                      ),
                    ],
                    gap(22),
                    text(
                      placing ? 'Closest passage' : 'After this change',
                      15,
                      color: gold,
                    ),
                    gap(10),
                    SelectableText(
                      next as String? ?? 'No matching passage found.',
                      style: type(
                        20,
                        height: 1.45,
                        color: Tones.of(context).ink,
                      ),
                    ),
                    gap(22),
                    Wrap(
                      spacing: 12,
                      runSpacing: 8,
                      children: [
                        if (next != null)
                          FilledButton(
                            onPressed: busy ? null : () => apply(item, true),
                            child: Text(
                              placing ? 'Use this passage' : 'Accept',
                            ),
                          ),
                        TextButton(
                          onPressed: busy ? null : () => apply(item, false),
                          child: Text(placing ? 'Keep unplaced' : 'Skip'),
                        ),
                      ],
                    ),
                  ],
                );
              },
            );
          }, retry: refresh),
        ),
      ),
    );
  }
}
