import 'package:material_ui/material_ui.dart';

import '../../domain/setup_plan.dart';
import '../../ui/surfaces.dart';
import '../../ui/typography.dart';
import '../i18n/language.dart';
import 'director.dart';
import 'fresh_step.dart';
import 'page.dart';
import 'pieces.dart';
import 'server_step.dart';

class PerchGhost extends StatelessWidget {
  const PerchGhost(this.step, this.director, {super.key});
  final PerchStep step;
  final PerchDirector director;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: switch (step) {
        PerchStep.server => [
          PerchGroup([
            PerchFieldFace(w.settingsServerAddress, director.address),
          ]),
          gap(14),
          PerchButton(w.setupConnecting, null),
          if (director.scans) ...[gap(10), const PerchScanButton(null)],
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 14, 14, 0),
            child: PerchMessage(w.perchServerHint),
          ),
        ],
        PerchStep.fresh => [
          const PerchParts(SetupPlan.fresh),
          gap(14),
          PerchButton(w.perchFreshBegin, null),
        ],
        PerchStep.account => [
          PerchGroup([
            PerchFieldFace(w.settingsUsername, director.reader),
            PerchFieldFace(w.settingsPassword, ''),
          ]),
          gap(14),
          PerchButton(w.optionsAccountSignIn, null),
        ],
      },
    );
  }
}

class PerchWaiting extends StatelessWidget {
  const PerchWaiting(this.director, {super.key});
  final PerchDirector director;

  @override
  Widget build(BuildContext context) {
    final step = director.step ?? PerchStep.account;
    return PerchPage(
      director,
      step: step,
      title: context.words.setupConnecting,
      subtitle: PerchSubtitle(switch (step) {
        PerchStep.server => context.words.setupConnectTitle,
        PerchStep.fresh => context.words.perchFreshTitle,
        PerchStep.account => '',
      }),
      form: ExcludeFocus(
        child: IgnorePointer(child: PerchGhost(step, director)),
      ),
      foot: const SizedBox(height: 44),
    );
  }
}

class PerchSubtitle extends StatelessWidget {
  const PerchSubtitle(this.words, {super.key});
  final String words;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 6),
    child: Text(
      words,
      textAlign: TextAlign.center,
      style: type(
        PhoneText.second.size,
        tracking: -.2,
        height: 1.5,
        color: perchQuiet(context),
      ),
    ),
  );
}
