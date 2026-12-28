import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/discovery.dart';
import '../../domain/shelf_draft.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../../ui/whole_label.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'shelf_words.dart';
import 'smart_rules.dart';

class ShelfEditor extends StatefulWidget {
  const ShelfEditor(this.session, this.smart, {this.original, super.key});
  final LibrarySession session;
  final bool smart;
  final Json? original;
  @override
  State<ShelfEditor> createState() => _ShelfEditor();
}

class _ShelfEditor extends State<ShelfEditor> {
  late final draft = ShelfDraft(widget.smart, original: widget.original);
  late Future<Json> shelves = widget.session.shelves.shelves();
  bool saving = false;
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  Timer? debounce;
  int? count;
  int revision = 0;
  int wpm = 0;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final pace = StyleScope.pace(context).wpm;
    if (wpm != pace) {
      wpm = pace;
      preview();
    }
  }

  void preview() {
    if (!widget.smart) return;
    debounce?.cancel();
    final version = ++revision;
    count = null;
    if (draft.ruleError != null) return;
    debounce = Timer(const Duration(milliseconds: 350), () async {
      try {
        final result = await widget.session.shelves.preview(draft.rules, wpm);
        if (mounted && revision == version) setState(() => count = result);
      } on Object catch (_) {}
    });
  }

  @override
  void dispose() {
    debounce?.cancel();
    super.dispose();
  }

  Future<void> save() async {
    if (saving ||
        widget.session.api.isDisplay ||
        widget.original?['mine'] == false) {
      return;
    }
    if (draft.problem case final problem?) {
      setState(() => errorSaid = (w) => shelfProblem(w, problem));
      return;
    }
    setState(() {
      errorSaid = null;
      saving = true;
    });
    try {
      final result = await holdPage(
        context,
        () => widget.session.shelves.save(
          draft.input,
          id: widget.original?['id'] as String?,
        ),
      );
      widget.session.refresh();
      if (mounted) leavePage(context, result);
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          saving = false;
          errorSaid = (w) => e is ApiFailure && e.code == 'shelf_limit'
              ? w.libraryShelfLimitReached
              : humanError(e);
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final title = widget.original != null
        ? context.words.libraryShelfEditTitle(widget.original!['name'])
        : widget.smart
        ? context.words.libraryShelfNewSmart
        : context.words.libraryShelfNewCollection;
    final sorts = {
      if (!widget.smart) 'manual': context.words.libraryShelfSortManual,
      'added': context.words.appRowRecent,
      'title': context.words.librarySortTitle,
      'author': context.words.librarySortAuthor,
    };
    return Subpage.flowing(
      (_) => title,
      (context) => Pending(
        shelves,
        (data) => SingleChildScrollView(
          padding: flowInsets(context, const EdgeInsets.all(20)),
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 640),
              child: AbsorbPointer(
                absorbing: saving,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    TextFormField(
                      initialValue: draft.name,
                      onChanged: (v) => draft.name = v,
                      decoration: labelled(context, context.words.settingsName),
                    ),
                    gap(16),
                    TextFormField(
                      initialValue: draft.description,
                      onChanged: (v) => draft.description = v,
                      maxLines: 3,
                      decoration: labelled(
                        context,
                        context.words.libraryShelfDescription,
                      ),
                    ),
                    if (widget.smart) ...[
                      SmartRules(
                        draft,
                        () => setState(preview),
                        widget.session.browse,
                        {
                          for (final l in items(data, 'libraries'))
                            l['id'] as String: l['name'] as String,
                        },
                        wpm,
                      ),
                      gap(12),
                      Semantics(
                        liveRegion: true,
                        child: Text(switch ((draft.ruleError, count)) {
                          (final problem?, _) => shelfProblem(
                            context.words,
                            problem,
                          ),
                          (_, final count?) => context.words.settingsBooks(
                            count,
                            count,
                          ),
                          _ => '',
                        }),
                      ),
                    ],
                    gap(20),
                    Text(context.words.settingsSortBy),
                    gap(6),
                    Wrap(
                      spacing: 8,
                      runSpacing: 6,
                      children: [
                        for (final e in sorts.entries)
                          ChoiceChip(
                            label: FitLine(Text(e.value)),
                            selected: draft.sort == e.key,
                            onSelected: (_) =>
                                setState(() => draft.sort = e.key),
                          ),
                      ],
                    ),
                    gap(12),
                    SwitchListTile(
                      contentPadding: EdgeInsets.zero,
                      value: draft.home,
                      title: Text(context.words.libraryMenuShowHome),
                      onChanged: (v) => setState(() => draft.home = v),
                    ),
                    if (!widget.smart)
                      SwitchListTile(
                        contentPadding: EdgeInsets.zero,
                        value: draft.shared,
                        title: Text(context.words.libraryShelfShare),
                        subtitle: Text(
                          context.words.clientOtherReadersCanSeeBooksTheyHave,
                        ),
                        onChanged: (v) => setState(() => draft.shared = v),
                      ),
                    if (error != null)
                      Semantics(liveRegion: true, child: Text(error!)),
                    gap(16),
                    if (saving)
                      const LinearProgressIndicator()
                    else
                      action(context.words.commonSave, Icons.check, save),
                    gap(28),
                  ],
                ),
              ),
            ),
          ),
        ),
        retry: () => setState(() => shelves = widget.session.shelves.shelves()),
      ),
    );
  }
}
