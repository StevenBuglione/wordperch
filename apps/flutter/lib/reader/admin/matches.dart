import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' as wire;
import '../account_controls.dart';
import '../settings/heading.dart';
import 'common.dart';

class LibraryMatches extends StatelessWidget {
  const LibraryMatches(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) {
    final calls = ApiCalls(api);
    return AccountPanel<
      wire.WorkMatches
    >('Review duplicates', calls.workMatches, (c, rows, update) {
      Future<void> apply(String label, Future<void> Function() change) async {
        if (!await confirm(
              c,
              '$label?',
              'This changes how the books appear for everyone. Files, notes and reading positions are kept.',
              label,
            ) ||
            !c.mounted) {
          return;
        }
        await update(() async {
          await change();
          return calls.workMatches();
        });
      }

      Future<void> decide(wire.WorkMatchesSuggestionsItem row, bool same) =>
          apply(
            same ? 'Group books' : 'Keep separate',
            () => calls.decideDifferentWorks(
              body: wire.WorkPair(a: row.a.work, b: row.b.work, same: same),
            ),
          );

      return ListView(
        padding: accountInsets(c) + HeadingRoom.inset(c),
        children: [
          section(
            'Possible matches',
            rows.suggestions.isEmpty
                ? 'No books need a decision.'
                : 'Compare the editions before grouping them.',
          ),
          for (final row in rows.suggestions)
            panel([
              _Title(row.a),
              const Divider(),
              _Title(row.b),
              gap(12),
              Text(switch (row.reason) {
                wire.WorkMatchesSuggestionsItemReason.file => 'Identical files',
                wire.WorkMatchesSuggestionsItemReason.isbn => 'Same ISBN',
                wire.WorkMatchesSuggestionsItemReason.titleAndAuthor =>
                  'Same title and author',
                wire.WorkMatchesSuggestionsItemReason.title => 'Same title',
              }),
              if (row.sameLibrary)
                const Text('Copies in the same library stay separate.'),
              actions([
                if (!row.sameLibrary)
                  TextButton(
                    onPressed: () => decide(row, true),
                    child: const Text('Group books'),
                  ),
                TextButton(
                  onPressed: () => decide(row, false),
                  child: const Text('Keep separate'),
                ),
              ]),
            ]),
          if (rows.links.isNotEmpty) section('Matched copies'),
          for (final row in rows.links)
            panel([
              text(row.title, 17, bold: true),
              Text('${row.library} · ${row.joined}'),
              TextButton(
                onPressed: () => apply('Separate copy', () async {
                  await calls.splitWorkCopy(work: row.work, copy: row.copy);
                }),
                child: const Text('Separate copy'),
              ),
            ]),
          if (rows.decisions.isNotEmpty) section('Previous decisions'),
          for (final row in rows.decisions)
            panel([
              _Title(row.a),
              const Divider(),
              _Title(row.b),
              gap(12),
              Text(
                row.decision == wire.WorkMatchesDecisionsItemDecision.same
                    ? 'Grouped'
                    : 'Kept separate',
              ),
              TextButton(
                onPressed: () => apply(
                  'Undo decision',
                  () => calls.reverseWorkDecision(a: row.a.work, b: row.b.work),
                ),
                child: const Text('Undo decision'),
              ),
            ]),
        ],
      );
    });
  }
}

class _Title extends StatelessWidget {
  const _Title(this.book);
  final wire.MatchBook book;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(book.title, 17, bold: true),
      Text([...?book.writers, book.library].join(' · ')),
    ],
  );
}
