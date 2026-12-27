import 'package:material_ui/material_ui.dart';

import '../../data/model_usage.dart';
import '../../kit.dart';
import '../../ui/hand_speed.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../intelligence/model_words.dart';
import '../intelligence/usage_words.dart';

class AnswerReceipt extends StatefulWidget {
  const AnswerReceipt(this.store, this.operation, {super.key});
  final ModelUsage store;
  final String operation;
  @override
  State<AnswerReceipt> createState() => _AnswerReceiptState();
}

class _AnswerReceiptState extends State<AnswerReceipt> {
  late Future<ModelReceipt?> initial = load();
  ModelReceipt? updated;
  String? notice;
  bool busy = false;

  Future<ModelReceipt?> load() => widget.store.answer(widget.operation);

  Future<void> check(ModelReceipt before, {bool? notCharged}) async {
    if (busy) return;
    setState(() {
      busy = true;
      notice = null;
    });
    try {
      final after = await widget.store.check(before, notCharged: notCharged);
      if (!mounted) return;
      updated = after;
      if (after.uncertain) {
        notice = shownWords.studyReceiptUnconfirmed(
          after.providerLabel(shownWords),
        );
      }
    } on Object catch (_) {
      notice = shownWords.studyReceiptUnreachable;
    } finally {
      if (mounted) {
        setState(() {
          busy = false;
        });
      }
    }
  }

  Widget fact(String label, String value) => Semantics(
    container: true,
    child: MergeSemantics(
      child: Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(child: text(label, 15, color: muted)),
            gap(12),
            Expanded(flex: 2, child: text(value, 15, bold: true, height: 1.32)),
          ],
        ),
      ),
    ),
  );

  List<Widget> fields(ModelReceipt r) => [
    fact(context.words.studyReceiptProvider, r.providerLabel(context.words)),
    fact(context.words.studyReceiptModel, modelTitle(context.words, r.model)),
    if (r.requestedModel case final asked?) ...[
      text(
        context.words.studyReceiptSubstituted(
          modelTitle(context.words, r.model),
          modelTitle(context.words, asked),
        ),
        15,
        color: muted,
      ),
      gap(10),
    ],
    fact(
      context.words.studyReceiptTokens,
      r.tokens(context.words) ?? context.words.studyReceiptNotReported,
    ),
    fact(context.words.studyReceiptCost, r.payment(context.words)),
    fact(context.words.studyReceiptResult, r.outcome(context.words)),
    if (r.uncertain) ...[
      text(context.words.optionsUncertain, 15, color: muted),
      gap(12),
      FilledButton(
        onPressed: busy ? null : () => check(r),
        child: Text(
          busy ? context.words.studyChecking : context.words.studyCheckAgain,
        ),
      ),
      OutlinedButton(
        onPressed: busy ? null : () => check(r, notCharged: true),
        child: Text(context.words.studyMarkNotCharged),
      ),
    ] else if (r.resolution == 'not_charged')
      OutlinedButton(
        onPressed: busy ? null : () => check(r, notCharged: false),
        child: Text(context.words.studyUndoNotCharged),
      ),
    if (notice != null) Semantics(liveRegion: true, child: text(notice!, 15)),
    gap(8),
    text(context.words.studyReceiptPrivate, 13, color: muted, height: 1.4),
  ];

  @override
  Widget build(BuildContext context) {
    final phone = MediaQuery.sizeOf(context).width < 600;
    void close() {
      if (!busy) Navigator.maybePop(context);
    }

    return PopScope(
      canPop: !busy,
      child: Dialog(
        alignment: phone ? Alignment.bottomCenter : Alignment.center,
        insetPadding: phone ? EdgeInsets.zero : const EdgeInsets.all(24),
        constraints: const BoxConstraints(maxWidth: 460),
        backgroundColor: Tones.of(context).raised,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.vertical(
            top: const Radius.circular(24),
            bottom: Radius.circular(phone ? 0 : 24),
          ),
        ),
        child: FutureBuilder<ModelReceipt?>(
          future: initial,
          builder: (c, snap) {
            final receipt = updated ?? snap.data;
            return SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(22, 0, 22, 20),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  HandDetector(
                    behavior: HitTestBehavior.opaque,
                    onVerticalDragEnd: (event) {
                      if ((event.primaryVelocity ?? 0) > 0) close();
                    },
                    child: Column(
                      children: [
                        gap(10),
                        if (phone)
                          Container(
                            width: 36,
                            height: 4,
                            decoration: BoxDecoration(
                              color: muted,
                              borderRadius: BorderRadius.circular(3),
                            ),
                          ),
                        gap(10),
                        Semantics(
                          header: true,
                          child: text(
                            context.words.studyAboutAnswer,
                            20,
                            bold: true,
                          ),
                        ),
                        gap(20),
                      ],
                    ),
                  ),
                  if (snap.connectionState != ConnectionState.done)
                    const Center(child: CircularProgressIndicator())
                  else if (snap.hasError) ...[
                    text(
                      context.words.studyReceiptLoadFailed(
                        humanError(snap.error!),
                      ),
                      15,
                    ),
                    TextButton(
                      onPressed: () => setState(() {
                        initial = load();
                      }),
                      child: Text(context.words.commonTryAgain),
                    ),
                  ] else if (receipt == null)
                    text(context.words.studyReceiptNone, 15)
                  else
                    ...fields(receipt),
                  gap(12),
                  OutlinedButton(
                    onPressed: busy ? null : close,
                    child: Text(context.words.commonDone),
                  ),
                ],
              ),
            );
          },
        ),
      ),
    );
  }
}
