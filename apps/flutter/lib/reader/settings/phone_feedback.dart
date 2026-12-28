import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../../ui/reader_segments.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../wide/column.dart';
import 'form_sheet.dart';
import 'heading.dart';
import 'pane.dart';
import 'phone_rows.dart';

class PhoneFeedback extends StatefulWidget {
  const PhoneFeedback({
    required this.report,
    required this.sending,
    required this.input,
    required this.kind,
    required this.choose,
    required this.send,
    super.key,
  });

  final bool report, sending;
  final TextEditingController input;
  final String kind;
  final ValueChanged<String> choose;
  final VoidCallback send;

  @override
  State<PhoneFeedback> createState() => _PhoneFeedbackState();
}

class _PhoneFeedbackState extends State<PhoneFeedback> {
  bool confirming = false;

  Future<void> leave(bool popped, Object? result) async {
    if (popped || confirming || widget.sending) return;
    confirming = true;
    final discard = await confirmChange(
      context,
      (w) => w.settingsDiscardMessage,
      (w) => w.clientUnsentFeedback,
      (w) => w.commonDiscard,
    );
    confirming = false;
    if (discard && mounted) leavePage(context);
  }

  double _spare(BuildContext context) =>
      displayOf(context).roomy && SettingsPane.of(context) == null
      ? WideColumn.side(context, most: WideColumn.words) - 16
      : 0;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final empty = widget.input.text.trim().isEmpty;
    final short = displayOf(context).short;
    final hint = widget.report || widget.kind == 'problem'
        ? w.settingsFeedbackProblemHint
        : w.settingsFeedbackIdeaHint;
    return PopScope<void>(
      canPop: !widget.sending && empty,
      onPopInvokedWithResult: leave,
      child: PreferencePage.flowing(
        widget.report ? w.clientReportABookIssue : w.settingsFeedback,
        (context) => ListView(
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          padding:
              accountInsets(context) +
              HeadingRoom.inset(context) +
              EdgeInsets.symmetric(horizontal: _spare(context)),
          children: [
            if (!widget.report) ...[
              AbsorbPointer(
                absorbing: widget.sending,
                child: ReaderSegments<String>(
                  values: {
                    'idea': w.studyFieldNameIdea,
                    'problem': w.adminFeedbackProblem,
                  },
                  selected: widget.kind,
                  choose: widget.choose,
                ),
              ),
              gap(short ? 10 : 22),
            ],
            PhoneGroup(
              [
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 20),
                  child: Semantics(
                    label: w.adminColumnMessage,
                    child: TextField(
                      controller: widget.input,
                      enabled: !widget.sending,
                      minLines: short ? 2 : 5,
                      maxLines: short ? 4 : 9,
                      maxLength: 4000,
                      textCapitalization: TextCapitalization.sentences,
                      style: type(17, color: tone.ink, tracking: -.12),
                      decoration: preferenceInput(context, hint).copyWith(
                        counterStyle: type(13, color: tone.secondary),
                        counterText: widget.input.text.length < 3600
                            ? ''
                            : null,
                      ),
                    ),
                  ),
                ),
              ],
              title: w.adminColumnMessage,
              footer: widget.report
                  ? w.clientBookReportNotice
                  : w.clientMessageNotice,
            ),
          ],
        ),
        actions: [
          if (widget.sending)
            SizedBox.square(
              dimension: 44,
              child: Center(
                child: CircularProgressIndicator.adaptive(
                  semanticsLabel: w.clientSending,
                ),
              ),
            )
          else
            FormAction(
              w.settingsSend,
              empty ? null : widget.send,
              icon: Icons.arrow_upward,
            ),
        ],
      ),
    );
  }
}
