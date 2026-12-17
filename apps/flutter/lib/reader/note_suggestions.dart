import '../ui/wp_glyph.dart';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/notebook.dart';
import '../kit.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'notes/suggestion_preview.dart';

/// Suggestions calculated by the server from the reader's own notes. The
/// separate, selection-based proposal editor never calls these endpoints.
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
  late Future<List<Json>> pending = widget.repository.suggestions();
  final operations = <String, String>{};
  bool busy = false;

  void reload() => setState(() {
    pending = widget.repository.suggestions();
  });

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
        // Reuse an operation after a lost reply only for the exact same set.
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
    } catch (error) {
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
    final phone = displayOf(context).mobile;
    final back = widget.fromNotebook ? w.appBackNotebook : w.commonBack;
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: EdgeInsets.fromLTRB(
            phone ? 20 : 40,
            phone ? 2 : 32,
            phone ? 20 : 40,
            phone ? 12 : 28,
          ),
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
                      child: text(
                        w.notesSuggestionsTitle,
                        phone ? 30 : 28,
                        bold: true,
                      ),
                    ),
                    text(
                      w.notesSuggestionsIntro,
                      16,
                      color: muted,
                      height: 1.45,
                    ),
                    Pending(pending, comparisons, retry: reload),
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
            key: ValueKey(id),
            accept: busy ? null : () => decide(items, ids: [id]),
            skip: busy ? null : () => decide(items, skip: id),
          ),
      ],
    );
  }
}
