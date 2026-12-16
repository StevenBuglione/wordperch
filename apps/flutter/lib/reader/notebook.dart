import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/discovery.dart';
import '../kit.dart';
import 'annotation_editor.dart';
import 'components.dart';
import 'library_session.dart';

class NotebookPage extends StatefulWidget {
  const NotebookPage(this.session, {super.key});
  final LibrarySession session;
  @override
  State<NotebookPage> createState() => _NotebookPage();
}

class _NotebookPage extends State<NotebookPage> {
  final entries = <Json>[];
  String filter = '';
  bool more = false, loading = false;
  Object? problem;
  int generation = 0;
  Json? selected;
  @override
  void initState() {
    super.initState();
    widget.session.addListener(reload);
    reload();
  }

  @override
  void dispose() {
    widget.session.removeListener(reload);
    super.dispose();
  }

  void reload() {
    generation++;
    selected = null;
    entries.clear();
    load();
  }

  Future<void> load() async {
    final version = generation, last = entries.lastOrNull;
    setState(() {
      loading = true;
      problem = null;
    });
    try {
      final result = await widget.session.api.get(
        Operation.readerNotebook,
        query: ifPresent(last),
      );
      if (mounted && version == generation) {
        entries.addAll(items(result, 'notes'));
        more = result['more'] == true;
      }
    } catch (e) {
      if (version == generation) problem = e;
    } finally {
      if (mounted && version == generation) setState(() => loading = false);
    }
  }

  Map<String, String> ifPresent(Json? last) => last == null
      ? {}
      : {'before': '${last["createdAt"]}', 'afterId': last['id'] as String};
  Future<void> open(Json note) async {
    final book = note['bookId'] as String?;
    if (book != null && !widget.session.api.isDisplay) {
      try {
        final latest = await widget.session.notes.all(book);
        final original = latest.where((n) => n.id == note['id']).firstOrNull;
        if (!mounted) return;
        if (original == null) {
          reload();
          return;
        }
        final saved = await showPage<bool>(
          context,
          AnnotationEditor(widget.session.notes, original: original),
        );
        if (mounted && saved == true) widget.session.refresh();
      } catch (e) {
        if (mounted) toast(context, humanError(e));
      }
      return;
    }
    if (displayOf(context).split) {
      setState(() => selected = note);
    } else {
      await showPage<void>(context, Subpage('Notebook', detail(note)));
    }
  }

  Widget detail(Json n) => ListView(
    padding: const EdgeInsets.all(28),
    children: [
      text(n['bookTitle'] as String, 15, color: gold),
      gap(14),
      SelectableText(
        n['body'] as String,
        style: type(21, book: true, height: 1.5),
      ),
    ],
  );
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final list = entries
        .where(
          (v) => [
            'title',
            'bookTitle',
            'quote',
            'body',
          ].any((k) => (v[k] as String? ?? '').toLowerCase().contains(filter)),
        )
        .toList();
    final browse = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text('Notebook', 34, book: true),
        gap(16),
        TextField(
          onChanged: (v) => setState(() => filter = v.trim().toLowerCase()),
          decoration: const InputDecoration(
            hintText: 'Search notes',
            prefixIcon: Icon(Icons.search),
          ),
        ),
        gap(14),
        Expanded(
          child: ListView.builder(
            itemCount: list.length + 1,
            itemBuilder: (c, i) {
              if (i == list.length) {
                if (loading) {
                  return const Center(
                    child: CircularProgressIndicator.adaptive(),
                  );
                }
                if (problem != null) {
                  return Notice(humanError(problem!), retry: load);
                }
                if (more) return action('Load more', Icons.expand_more, load);
                return list.isEmpty
                    ? Notice(
                        filter.isEmpty
                            ? 'Select a passage while reading to keep your first note.'
                            : 'No matching notes.',
                      )
                    : const SizedBox.shrink();
              }
              final n = list[i];
              return ListTile(
                contentPadding: const EdgeInsets.symmetric(horizontal: 6),
                selected: selected == n,
                onTap: () => open(n),
                title: Text(
                  n['title'] as String,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                ),
                subtitle: Text(
                  n['bookTitle'] as String,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                trailing: const Icon(Icons.chevron_right),
              );
            },
          ),
        ),
      ],
    );
    return Padding(
      padding: EdgeInsets.fromLTRB(d.inset, 20, d.inset, 0),
      child: d.split && selected != null
          ? Row(
              children: [
                SizedBox(width: 325, child: browse),
                const VerticalDivider(),
                Expanded(child: detail(selected!)),
              ],
            )
          : Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 745),
                child: browse,
              ),
            ),
    );
  }
}
