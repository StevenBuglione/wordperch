import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/discovery.dart';
import '../../domain/shelf_draft.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../account_controls.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/form_sheet.dart';
import '../settings/heading.dart';
import '../settings/phone_choice.dart';
import '../settings/phone_rows.dart';
import 'rule_pages.dart';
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
  final scroll = ScrollController();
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
    scroll.dispose();
    super.dispose();
  }

  void complain(Retold said) {
    setState(() {
      saving = false;
      errorSaid = said;
    });
    if (scroll.hasClients) scroll.jumpTo(0);
  }

  Future<void> save() async {
    if (saving ||
        widget.session.api.isDisplay ||
        widget.original?['mine'] == false) {
      return;
    }
    if (draft.problem case final problem?) {
      return complain((w) => shelfProblem(w, problem));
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
        complain(
          (w) => e is ApiFailure && e.code == 'shelf_limit'
              ? w.libraryShelfLimitReached
              : humanError(e),
        );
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
    final nameless = draft.name.trim().isEmpty;
    return PreferencePage.flowing(
      title,
      (context) => Pending(
        shelves,
        (data) => AbsorbPointer(
          absorbing: saving,
          child: ListView(
            controller: scroll,
            keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
            padding: formInsets(context),
            children: _fields(context, data, sorts),
          ),
        ),
        retry: () => setState(() => shelves = widget.session.shelves.shelves()),
      ),
      actions: [
        if (saving)
          const SizedBox.square(
            dimension: 44,
            child: Center(child: CircularProgressIndicator.adaptive()),
          )
        else
          FormAction(context.words.commonSave, nameless ? null : save),
      ],
    );
  }

  List<Widget> _fields(
    BuildContext context,
    Json data,
    Map<String, String> sorts,
  ) {
    final w = context.words;
    return [
      if (error case final message?)
        Semantics(
          liveRegion: true,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(20, 0, 20, 16),
            child: text(message, 15, color: Tones.of(context).danger),
          ),
        ),
      PhoneGroup([
        RuleField(
          w.settingsName,
          initial: draft.name,
          changed: (v) => setState(() => draft.name = v),
        ),
        RuleField(
          w.libraryShelfDescription,
          initial: draft.description,
          changed: (v) => draft.description = v,
          lines: 3,
        ),
      ]),
      if (widget.smart)
        SmartRules(
          draft,
          () => setState(preview),
          widget.session.browse,
          {
            for (final l in items(data, 'libraries'))
              l['id'] as String: l['name'] as String,
          },
          wpm,
          count,
        ),
      PhoneGroup([
        PhoneChoice<String>(
          w.settingsSortBy,
          sorts,
          draft.sort,
          (v) => setState(() => draft.sort = v),
        ),
        PhoneToggle(
          w.libraryMenuShowHome,
          draft.home,
          (v) => setState(() => draft.home = v),
        ),
        if (!widget.smart)
          PhoneToggle(
            w.libraryShelfShare,
            draft.shared,
            (v) => setState(() => draft.shared = v),
            subtitle: w.clientOtherReadersCanSeeBooksTheyHave,
          ),
      ]),
    ];
  }
}
