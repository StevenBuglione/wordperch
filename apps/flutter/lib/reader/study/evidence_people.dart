import 'dart:ui' show SemanticsRole;

import 'package:flutter/material.dart';

import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';

/// The book's own spelling and the order of first mention match the recap.
/// A restored selection past the first six must be visible immediately.
class EvidencePeople extends StatefulWidget {
  const EvidencePeople(this.people, this.selected, this.pick, {super.key});

  final Map<String, List<int>> people;
  final String selected;
  final ValueChanged<int> pick;

  @override
  State<EvidencePeople> createState() => _EvidencePeopleState();
}

class _EvidencePeopleState extends State<EvidencePeople> {
  static const limit = 6;
  late bool expanded = !widget.people.keys
      .take(limit)
      .contains(widget.selected);

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final names = widget.people.keys.toList();
    return Wrap(
      spacing: 8,
      runSpacing: 6,
      children: [
        Semantics(
          role: SemanticsRole.tabBar,
          child: Wrap(
            spacing: 8,
            runSpacing: 6,
            children: [
              for (final (index, name)
                  in names.take(expanded ? names.length : limit).indexed)
                _tab(context, index, name, tv),
            ],
          ),
        ),
        if (!expanded && names.length > limit)
          action(
            context.words.studyShowAll(names.length),
            null,
            () => setState(() => expanded = true),
            tv: tv,
          ),
      ],
    );
  }

  Widget _tab(BuildContext context, int index, String name, bool tv) {
    final count = widget.people[name]!.length;
    final active = name == widget.selected;
    final tones = Tones.of(context);
    return Semantics(
      role: SemanticsRole.tab,
      selected: active,
      label: name,
      hint: context.words.studyPassages(count, count),
      child: InkWell(
        borderRadius: BorderRadius.circular(16),
        onTap: () => widget.pick(index),
        child: ExcludeSemantics(
          child: Container(
            constraints: BoxConstraints(minHeight: tv ? 72 : 44, minWidth: 44),
            padding: const EdgeInsets.symmetric(horizontal: 10),
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              mainAxisSize: MainAxisSize.min,
              children: [
                text(
                  name,
                  tv ? 25 : 16,
                  color: active ? tones.ink : muted,
                  bold: true,
                ),
                gap(4),
                Container(
                  height: tv ? 4 : 3,
                  width: tv ? 34 : 22,
                  decoration: BoxDecoration(
                    color: active ? tones.accent : Colors.transparent,
                    borderRadius: BorderRadius.circular(4),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
