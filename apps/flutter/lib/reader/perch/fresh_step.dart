import 'package:material_ui/material_ui.dart';

import '../../domain/setup_plan.dart';
import '../../ui/surfaces.dart';
import '../../ui/typography.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'director.dart';
import 'ghost.dart';
import 'page.dart';
import 'pieces.dart';

class PerchFreshStep extends StatelessWidget {
  const PerchFreshStep(
    this.director, {
    required this.address,
    required this.busy,
    required this.begin,
    required this.another,
    this.plan = SetupPlan.fresh,
    this.problem,
    super.key,
  });
  final PerchDirector director;
  final String address;
  final String? problem;
  final bool busy;
  final VoidCallback begin, another;
  final SetupPlan plan;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PerchPage(
      director,
      step: PerchStep.fresh,
      title: w.perchFreshTitle,
      subtitle: ExcludeSemantics(child: PerchSubtitle(w.perchFreshTitle)),
      form: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          PerchParts(plan),
          gap(14),
          PerchButton(
            busy ? w.setupConnecting : w.perchFreshBegin,
            busy ? null : begin,
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 12, 14, 0),
            child: PerchMessage(problem ?? address, wrong: problem != null),
          ),
        ],
      ),
      foot: PerchFoot([
        PerchLink(w.perchDifferentServer, busy ? null : another),
      ]),
    );
  }
}

class PerchParts extends StatelessWidget {
  const PerchParts(this.plan, {super.key});
  final SetupPlan plan;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PerchGroup(indent: 18, [
      for (final (i, part) in SetupPart.values.indexed)
        _Part(
          i + 1,
          switch (part) {
            SetupPart.owner => w.setupPhoneAccount,
            SetupPart.books => w.perchFreshBooks,
            SetupPart.ai => w.setupPhoneAi,
            SetupPart.people => w.perchFreshPeople,
          },
          done: plan.of(part) == PartState.done,
          waits: part == SetupPart.ai || part == SetupPart.people,
        ),
    ]);
  }
}

class _Part extends StatelessWidget {
  const _Part(
    this.number,
    this.name, {
    required this.done,
    required this.waits,
  });
  final int number;
  final String name;
  final bool done, waits;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    const ink = Color(0xff2b1a00);
    return MergeSemantics(
      child: Semantics(
        value: done ? w.setupPhoneDone : null,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 46),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 8),
            child: Row(
              spacing: 12,
              children: [
                ExcludeSemantics(
                  child: DecoratedBox(
                    decoration: const BoxDecoration(
                      shape: BoxShape.circle,
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        colors: [Color(0xffffe08a), Color(0xffe8a33a)],
                      ),
                    ),
                    child: SizedBox.square(
                      dimension: 24,
                      child: Center(
                        child: done
                            ? const WpGlyph(
                                Icons.check_rounded,
                                size: 16,
                                color: ink,
                              )
                            : Text(
                                '$number',
                                textScaler: TextScaler.noScaling,
                                style: type(
                                  13,
                                  weight: FontWeight.w600,
                                  height: 1,
                                  color: ink,
                                ),
                              ),
                      ),
                    ),
                  ),
                ),
                Expanded(
                  child: Text(
                    name,
                    style: type(
                      17,
                      tracking: -.2,
                      height: 1.3,
                      color: perchPalette(context).ink,
                    ),
                  ),
                ),
                if (waits && !done)
                  Text(
                    w.perchFreshWait,
                    style: type(15, height: 1.3, color: perchQuiet(context)),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
