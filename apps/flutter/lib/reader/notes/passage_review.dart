import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/notebook.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';

class PassageReview extends StatefulWidget {
  const PassageReview(this.repository, {required this.book, super.key});
  final Notebook repository;
  final String book;
  @override
  State<PassageReview> createState() => _PassageReview();
}

class _PassageReview extends State<PassageReview> {
  late Future<List<Json>> suggestions = load();
  bool busy = false;
  Future<List<Json>> load() => widget.repository.placements(widget.book);
  void refresh() => setState(() {
    suggestions = load();
  });
  Future<void> apply(Json entry, bool accept) async {
    if (busy) return;
    final id = (entry['note'] as Json)['id'] as String;
    setState(() => busy = true);
    try {
      await widget.repository.place(id, accept ? entry['spot'] as Json : null);
      if (mounted) refresh();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Subpage(
      flows: true,
      context.words.clientReviewPassages,
      Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 790),
          child: Pending(suggestions, (items) {
            if (items.isEmpty) {
              return Notice(context.words.clientNoPassagesNeedReview);
            }
            return ListView.separated(
              itemCount: items.length,
              padding: const EdgeInsets.all(22),
              separatorBuilder: (_, _) => const Divider(height: 40),
              itemBuilder: (c, i) {
                final item = items[i],
                    before = item['note'] as Json,
                    spot = item['spot'] as Json?;
                final next = spot?['text'] as String?;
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
                      before['quote'] as String,
                      18,
                      lines: 200,
                      color: muted,
                      height: 1.52,
                    ),
                    gap(22),
                    text(context.words.clientClosestPassage, 15, color: gold),
                    gap(10),
                    SelectableText(
                      next ?? 'No matching passage found.',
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
                            child: Text(context.words.clientUseThisPassage),
                          ),
                        TextButton(
                          onPressed: busy ? null : () => apply(item, false),
                          child: Text(context.words.clientKeepUnplaced),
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
