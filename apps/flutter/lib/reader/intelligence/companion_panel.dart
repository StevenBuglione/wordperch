import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/companion_practice.dart';
import '../../data/computer_links.dart' show samplePassage;
import '../../data/reading_models.dart';
import '../../kit.dart';
import '../components.dart';

const _sample = '“$samplePassage”';

class CompanionPanel extends StatefulWidget {
  const CompanionPanel(this.store, {super.key});
  final ReadingModels store;
  @override
  State<CompanionPanel> createState() => _CompanionPanelState();
}

class _CompanionPanelState extends State<CompanionPanel> {
  late final request = CompanionPractice(widget.store.api, widget.store.reader);
  bool dismissed = false;
  @override
  void dispose() {
    if (!dismissed) request.dispose();
    super.dispose();
  }

  void close() {
    if (dismissed) return;
    request.dispose();
    setState(() => dismissed = true);
  }

  String get caption => switch (request.status) {
    'idle' =>
      'Ask for a free sample explanation. No account, book text or credits are used.',
    'contacting' => 'Contacting your computer…',
    'claimed' => 'Preparing your sample…',
    'waiting' || 'pending' =>
      'Match this code in WordPerch Personal on your computer within 90 seconds.',
    'completed' when request.answer != null => 'Practice explanation',
    'declined' => 'Declined on your computer.',
    'cancelled' => 'Request cancelled.',
    'expired' => 'This code expired.',
    _ =>
      'Couldn’t finish the sample. Check your computer and reopen Intelligence.',
  };

  @override
  Widget build(BuildContext context) {
    if (dismissed) return const SizedBox.shrink();
    final tv = displayOf(context).couch;
    return ListenableBuilder(
      listenable: request,
      builder: (context, _) {
        final idle = request.status == 'idle';
        final passage = idle ? _sample : request.answer;
        return Padding(
          padding: EdgeInsets.symmetric(horizontal: tv ? 22 : 16, vertical: 16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Semantics(
                header: true,
                child: text(
                  context.words.settingsPracticeComputer,
                  tv ? 26 : 17,
                  bold: true,
                ),
              ),
              gap(tv ? 18 : 12),
              Semantics(
                liveRegion: true,
                container: true,
                child: AnimatedSize(
                  alignment: Alignment.topLeft,
                  duration: MediaQuery.disableAnimationsOf(context)
                      ? Duration.zero
                      : const Duration(milliseconds: 200),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      if (request.code case final String code) ...[
                        Semantics(
                          excludeSemantics: true,
                          label:
                              '${request.target} code ${code.split('').join(' ')}',
                          child: text(
                            '${request.target} $code',
                            tv ? 44 : 30,
                            bold: true,
                            color: gold,
                          ),
                        ),
                        gap(10),
                      ],
                      text(caption, tv ? 23 : 15, color: muted, height: 1.35),
                      if (passage != null) ...[
                        gap(10),
                        text(passage, tv ? 32 : 21, book: true, height: 1.32),
                      ],
                    ],
                  ),
                ),
              ),
              gap(tv ? 18 : 12),
              action(
                idle
                    ? context.words.optionsCompanionRequest
                    : request.waiting
                    ? context.words.optionsCompanionCancel
                    : context.words.commonDone,
                null,
                idle ? request.start : close,
                primary: !request.waiting,
                tv: tv,
              ),
            ],
          ),
        );
      },
    );
  }
}
