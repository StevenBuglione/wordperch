import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/scan_code.dart';
import '../../i18n/language.dart';
import '../../server_step.dart';
import 'look.dart';

class CouchServerStep extends StatelessWidget {
  const CouchServerStep(this.step, {super.key});
  final ServerStep step;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    padding: const EdgeInsets.fromLTRB(CouchSize.edge, 84, CouchSize.edge, 62),
    child: Align(
      alignment: Alignment.topLeft,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 940),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const CouchBrand(),
            gap(30),
            Semantics(
              header: true,
              child: text(
                step.title,
                64,
                weight: FontWeight.w700,
                tracking: -1.2,
                height: 1.1,
              ),
            ),
            gap(16),
            text(
              step.body,
              29,
              color: Tones.of(context).secondary,
              height: 1.35,
            ),
            gap(30),
            step.content,
            if (step.problem case final problem?) ...[
              gap(18),
              CouchProblem(problem, calm: step.calm),
            ],
            gap(24),
            _buttons(context),
          ],
        ),
      ),
    ),
  );

  Widget _buttons(BuildContext context) => ListenableBuilder(
    listenable: step.typed ?? const AlwaysStoppedAnimation(0),
    builder: (context, _) {
      final ready = step.typed?.text.trim().isNotEmpty ?? true;
      return Wrap(
        spacing: 20,
        runSpacing: 16,
        children: [
          ExcludeFocus(
            excluding: !ready,
            child: Opacity(
              opacity: ready ? 1 : .45,
              child: CouchButton(
                step.button,
                null,
                () => step.submit?.call(),
                first: step.focusButton,
              ),
            ),
          ),
          if (step.alternate case final other?)
            CouchButton(context.words.setupUseAnotherAddress, null, other),
        ],
      );
    },
  );
}

class CouchBrand extends StatelessWidget {
  const CouchBrand({super.key});

  @override
  Widget build(BuildContext context) =>
      text('WordPerch', 31, weight: FontWeight.w700, tracking: -.4);
}

class CouchProblem extends StatelessWidget {
  const CouchProblem(this.message, {this.calm = false, super.key});
  final bool calm;
  final String message;

  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    child: text(
      message,
      27,
      color: calm ? Tones.of(context).ink : Theme.of(context).colorScheme.error,
    ),
  );
}

class CouchLink extends StatelessWidget {
  const CouchLink(this.link, {super.key});
  final String link;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 20,
    children: [
      ScanCode(link, context.words.setupFinishWebQr, side: 300),
      text(link, 29, weight: FontWeight.w600, lines: 2),
    ],
  );
}
