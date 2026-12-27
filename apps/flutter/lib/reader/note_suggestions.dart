import 'dart:async';
import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/notebook.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'book_parts.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'notes/suggestion_preview.dart';

class NoteSuggestions extends StatefulWidget {
  const NoteSuggestions(
    this.repository, {
    this.fromNotebook = false,
    super.key,
  });
  final Notebook repository;
  final bool fromNotebook;

  @override
  State<NoteSuggestions> createState() => _NoteSuggestions();
}

class _NoteSuggestions extends State<NoteSuggestions> {
  late Future<List<Json>> pending = load();
  final parts = <String, BookParts>{};
  final operations = <String, String>{};
  bool busy = false;

  void reload() => setState(() {
    pending = load();
  });

  Future<List<Json>> load() async {
    final found = await widget.repository.suggestions();
    unawaited(name({for (final item in found) item['bookId'] as String}));
    return found;
  }

  Future<void> name(Set<String> books) async {
    final catalog = Catalog(widget.repository.api);
    for (final book in books.difference(parts.keys.toSet())) {
      try {
        final details = await catalog.details(book);
        if (!mounted) return;
        setState(() => parts[book] = BookParts.of(details));
      } on ApiFailure {
        continue;
      }
    }
  }

  Future<void> decide(
    List<Json> current, {
    List<String>? ids,
    String? skip,
  }) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      final done = <String>{};
      if (skip != null) {
        await widget.repository.skip(skip);
        done.add(skip);
      } else {
        final key = jsonEncode(ids!);
        final result = await widget.repository.accept(
          ids,
          operations.putIfAbsent(key, () => const Uuid().v4()),
        );
        if (!mounted) return;
        operations.remove(key);
        final changed = (result['changed'] as List).length;
        final stale = (result['stale'] as List? ?? []).length;
        final w = context.words;
        toast(
          context,
          [
            w.notesSuggestionsChanged(changed, changed),
            if (stale > 0) w.notesSuggestionsStale(stale, stale),
          ].join(' '),
        );
        if (stale > 0) {
          reload();
          return;
        }
        done.addAll((result['accepted'] as List).cast<String>());
      }
      if (!mounted) return;
      setState(() {
        pending = Future.value(
          current.where((item) => !done.contains(item['id'])).toList(),
        );
      });
    } on Object catch (error) {
      if (!mounted) return;
      final w = context.words;
      final message = humanError(error);
      toast(
        context,
        skip != null
            ? w.notesSkipFailed(message)
            : w.notesSuggestionsFailed(message),
      );
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final intro = text(
      w.notesSuggestionsIntro,
      16,
      color: muted,
      height: 1.45,
      phone: PhoneText.second,
    );
    final suggestions = Pending(pending, comparisons, retry: reload);
    if (displayOf(context).mobile) {
      return Subpage.flowing(
        (w) => w.notesSuggestionsTitle,
        (context) => ListView(
          padding: flowInsets(
            context,
            const EdgeInsets.fromLTRB(20, 12, 20, 12),
          ),
          children: [intro, gap(18), suggestions],
        ),
      );
    }
    final back = widget.fromNotebook ? w.appBackNotebook : w.commonBack;
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(40, 32, 40, 28),
          child: Align(
            alignment: Alignment.topCenter,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 900),
              child: SingleChildScrollView(
                child: Column(
                  spacing: 18,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: Press(
                        back,
                        () => Navigator.maybePop(context),
                        ConstrainedBox(
                          constraints: const BoxConstraints(minHeight: 44),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            spacing: 4,
                            children: [
                              const WpGlyph(Icons.chevron_left, size: 20),
                              Flexible(child: text(back, 17)),
                            ],
                          ),
                        ),
                      ),
                    ),
                    Semantics(
                      container: true,
                      header: true,
                      headingLevel: 2,
                      child: text(w.notesSuggestionsTitle, 28, bold: true),
                    ),
                    intro,
                    suggestions,
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget comparisons(List<Json> items) {
    final w = context.words;
    if (items.isEmpty) {
      return Semantics(
        container: true,
        liveRegion: true,
        child: text(w.notesSuggestionsNone, 17, color: muted),
      );
    }
    final ids = items.map((item) => item['id'] as String).toList();
    return Column(
      spacing: 18,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (items.length > 1)
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: SuggestionAction(
              w.notesSuggestionsAcceptAll(items.length),
              busy ? null : () => decide(items, ids: ids),
            ),
          ),
        for (final (i, id) in ids.indexed)
          SuggestionPreview(
            items[i],
            parts: parts[items[i]['bookId']],
            key: ValueKey(id),
            accept: busy ? null : () => decide(items, ids: [id]),
            skip: busy ? null : () => decide(items, skip: id),
          ),
      ],
    );
  }
}
