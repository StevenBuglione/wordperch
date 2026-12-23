import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/note_sheet.dart';
import '../../../domain/notebook_visuals/told.dart';
import '../../cover_tint.dart';
import '../../haptics.dart';
import '../../press.dart';
import 'copy.dart';
import 'line_glyph.dart';
import 'look.dart';

class RuleList extends StatefulWidget {
  const RuleList({
    required this.rules,
    required this.tint,
    required this.copy,
    required this.add,
    required this.change,
    required this.remove,
    super.key,
  });
  final List<NoteRule> rules;
  final CoverTint tint;
  final NotebookCopy copy;
  final ValueChanged<String> add;
  final void Function(NoteRule rule, String words) change;
  final ValueChanged<NoteRule> remove;

  @override
  State<RuleList> createState() => _RuleListState();
}

class _RuleListState extends State<RuleList> {
  late List<NoteRule> shown = [...widget.rules];
  final leaving = <String>{};
  final entered = <String>{};
  String? editing;
  bool adding = false;

  @override
  void didUpdateWidget(RuleList old) {
    super.didUpdateWidget(old);
    final wanted = {for (final rule in widget.rules) rule.id};
    final known = {for (final rule in shown) rule.id};
    final next = [...widget.rules];
    for (final (i, rule) in shown.indexed) {
      if (wanted.contains(rule.id)) continue;
      leaving.add(rule.id);
      next.insert(i.clamp(0, next.length), rule);
    }
    leaving.removeAll(wanted);
    entered.addAll(wanted.difference(known));
    shown = next;
  }

  void _gone(String id) {
    if (!leaving.remove(id)) return;
    setState(() => shown = [...shown]..removeWhere((rule) => rule.id == id));
  }

  void _save(NoteRule? rule, String words) {
    final said = words.trim();
    setState(() {
      editing = null;
      adding = false;
    });
    if (said.isEmpty) return;
    if (rule == null) {
      Haptics.press();
      widget.add(said);
    } else if (said != rule.words) {
      widget.change(rule, said);
    }
  }

  @override
  Widget build(BuildContext context) {
    final look = NotebookLook.of(context, widget.tint), copy = widget.copy;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: Padding(
            padding: const EdgeInsets.only(bottom: 9),
            child: Text(copy.rules, style: look.section),
          ),
        ),
        for (final rule in shown)
          _Folding(
            key: ValueKey(rule.id),
            open: !leaving.contains(rule.id),
            fresh: entered.contains(rule.id),
            closed: () => _gone(rule.id),
            child: DecoratedBox(
              decoration: BoxDecoration(
                border: Border(top: BorderSide(color: look.hair)),
              ),
              child: editing == rule.id
                  ? _Writing(
                      look: look,
                      copy: copy,
                      words: rule.words,
                      done: (words) => _save(rule, words),
                      remove: () {
                        Haptics.press();
                        setState(() => editing = null);
                        widget.remove(rule);
                      },
                    )
                  : _Rule(
                      rule,
                      look: look,
                      copy: copy,
                      edit: () => setState(() {
                        editing = rule.id;
                        adding = false;
                      }),
                      remove: () => widget.remove(rule),
                    ),
            ),
          ),
        DecoratedBox(
          decoration: BoxDecoration(
            border: Border(top: BorderSide(color: look.hair)),
          ),
          child: adding
              ? _Writing(
                  look: look,
                  copy: copy,
                  words: '',
                  done: (words) => _save(null, words),
                )
              : Press(
                  copy.addRule,
                  () => setState(() {
                    adding = true;
                    editing = null;
                  }),
                  _Line(
                    glyph: Icons.add,
                    look: look,
                    child: Text(
                      copy.addRule,
                      style: look.strong.copyWith(color: look.first),
                    ),
                  ),
                  radius: 14,
                  grow: false,
                ),
        ),
      ],
    );
  }
}

class _Line extends StatelessWidget {
  const _Line({required this.glyph, required this.look, required this.child});
  final IconData glyph;
  final NotebookLook look;
  final Widget child;

  @override
  Widget build(BuildContext context) => ConstrainedBox(
    constraints: const BoxConstraints(minHeight: 52),
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 14),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          LineGlyph(
            glyph,
            beside: look.strong,
            size: 20,
            gap: 12,
            color: look.first,
          ),
          Expanded(child: child),
        ],
      ),
    ),
  );
}

class _Rule extends StatelessWidget {
  const _Rule(
    this.rule, {
    required this.look,
    required this.copy,
    required this.edit,
    required this.remove,
  });
  final NoteRule rule;
  final NotebookLook look;
  final NotebookCopy copy;
  final VoidCallback edit, remove;

  @override
  Widget build(BuildContext context) {
    final trouble = rule.trouble;
    return Semantics(
      customSemanticsActions: {
        CustomSemanticsAction(label: copy.removeRule): remove,
      },
      child: Press(
        trouble == null ? rule.words : told([rule.words, trouble]),
        edit,
        _Line(
          glyph: trouble == null ? Icons.check : Icons.error_outline,
          look: look,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                rule.words,
                style: look.line.copyWith(fontSize: 16, height: 1.36),
              ),
              if (trouble != null)
                Padding(
                  padding: const EdgeInsets.only(top: 3),
                  child: Text(trouble, style: look.small),
                ),
            ],
          ),
        ),
        radius: 14,
        grow: false,
      ),
    );
  }
}

class _Writing extends StatefulWidget {
  const _Writing({
    required this.look,
    required this.copy,
    required this.words,
    required this.done,
    this.remove,
  });
  final NotebookLook look;
  final NotebookCopy copy;
  final String words;
  final ValueChanged<String> done;
  final VoidCallback? remove;

  @override
  State<_Writing> createState() => _WritingState();
}

class _WritingState extends State<_Writing> {
  late final text = TextEditingController(text: widget.words);

  @override
  void dispose() {
    text.dispose();
    super.dispose();
  }

  Widget _action(String label, VoidCallback run, Color color) => Press(
    label,
    run,
    ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 44, minWidth: 48),
      child: Center(
        widthFactor: 1,
        child: Text(label, style: widget.look.strong.copyWith(color: color)),
      ),
    ),
    grow: false,
  );

  @override
  Widget build(BuildContext context) {
    final look = widget.look, copy = widget.copy;
    final style = look.line.copyWith(fontSize: 16, height: 1.36);
    return Padding(
      padding: const EdgeInsets.only(top: 10, bottom: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          DecoratedBox(
            decoration: look.card(radius: 16),
            child: TextField(
              controller: text,
              autofocus: true,
              minLines: 1,
              maxLines: 5,
              textCapitalization: TextCapitalization.sentences,
              textInputAction: TextInputAction.done,
              keyboardType: TextInputType.text,
              style: style,
              cursorColor: look.first,
              onSubmitted: widget.done,
              decoration: InputDecoration(
                hintText: copy.ruleHint,
                hintStyle: style.copyWith(color: look.quiet),
                hintMaxLines: 3,
                filled: false,
                border: InputBorder.none,
                enabledBorder: InputBorder.none,
                focusedBorder: InputBorder.none,
                contentPadding: const EdgeInsets.fromLTRB(16, 13, 16, 13),
              ),
            ),
          ),
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            children: [
              if (widget.remove case final remove?)
                _action(copy.removeRule, remove, look.quiet)
              else
                const SizedBox.shrink(),
              _action(copy.done, () => widget.done(text.text), look.first),
            ],
          ),
        ],
      ),
    );
  }
}

class _Folding extends StatefulWidget {
  const _Folding({
    required this.open,
    required this.fresh,
    required this.closed,
    required this.child,
    super.key,
  });
  final bool open, fresh;
  final VoidCallback closed;
  final Widget child;

  @override
  State<_Folding> createState() => _FoldingState();
}

class _FoldingState extends State<_Folding>
    with SingleTickerProviderStateMixin {
  late final AnimationController clock;
  late final CurvedAnimation tall, seen;

  @override
  void initState() {
    super.initState();
    clock = AnimationController(
      vsync: this,
      value: widget.fresh ? 0 : 1,
      duration: const Duration(milliseconds: 420),
      reverseDuration: const Duration(milliseconds: 280),
    );
    tall = CurvedAnimation(
      parent: clock,
      curve: NotebookLook.settle,
      reverseCurve: Curves.easeInOutCubic,
    );
    seen = CurvedAnimation(
      parent: clock,
      curve: const Interval(.25, 1, curve: Curves.easeOut),
      reverseCurve: const Interval(.4, 1),
    );
    clock.addStatusListener((status) {
      if (status.isDismissed && !widget.open) widget.closed();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (clock.value == 0 && widget.open) _turn();
  }

  @override
  void didUpdateWidget(_Folding old) {
    super.didUpdateWidget(old);
    if (old.open != widget.open) _turn();
  }

  void _turn() {
    if (MediaQuery.disableAnimationsOf(context)) {
      if (widget.open) {
        clock.value = 1;
      } else {
        WidgetsBinding.instance.addPostFrameCallback((_) => clock.value = 0);
      }
    } else if (widget.open) {
      clock.forward();
    } else {
      clock.reverse();
    }
  }

  @override
  void dispose() {
    tall.dispose();
    seen.dispose();
    clock.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => SizeTransition(
    sizeFactor: tall,
    alignment: const AlignmentDirectional(-1, -1),
    child: FadeTransition(opacity: seen, child: widget.child),
  );
}
