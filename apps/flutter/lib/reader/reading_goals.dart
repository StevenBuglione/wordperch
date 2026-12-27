import 'package:material_ui/material_ui.dart';

import '../data/activity.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'settings/form_sheet.dart';
import 'settings/phone_rows.dart';

class GoalsForm extends StatefulWidget {
  const GoalsForm(this.activity, this.stats, {super.key});
  final Activity activity;
  final ReadingActivity stats;
  @override
  State<GoalsForm> createState() => _GoalsForm();
}

class _GoalsForm extends State<GoalsForm> {
  late final minutes = TextEditingController(
    text: widget.stats.goals['minutesPerDay']?.toString(),
  );
  late final books = TextEditingController(
    text: widget.stats.goals['booksPerYear']?.toString(),
  );
  final form = GlobalKey<FormState>();
  bool busy = false;
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  @override
  void dispose() {
    minutes.dispose();
    books.dispose();
    super.dispose();
  }

  Future<void> save() async {
    if (busy || !form.currentState!.validate()) return;
    setState(() {
      busy = true;
      errorSaid = null;
    });
    try {
      await holdPage(
        context,
        () => widget.activity.goals(
          widget.stats.revision,
          books: int.tryParse(books.text.trim()),
          minutes: int.tryParse(minutes.text.trim()),
        ),
      );
      if (mounted) leavePage(context, true);
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          busy = false;
          errorSaid = (_) => humanError(e);
        });
      }
    }
  }

  Widget goal(String label, TextEditingController input, int max) {
    final phone = displayOf(context).mobile;
    final large = MediaQuery.textScalerOf(context).scale(20) > 25;
    final field = TextFormField(
      controller: input,
      enabled: !busy,
      keyboardType: TextInputType.number,
      textInputAction: input == minutes
          ? TextInputAction.next
          : TextInputAction.done,
      onFieldSubmitted: input == books ? (_) => save() : null,
      decoration: phone
          ? preferenceInput(context, context.words.settingsNoGoal)
          : InputDecoration(labelText: label),
      textAlign: phone && !large ? TextAlign.end : TextAlign.start,
      style: phone
          ? type(17, color: Tones.of(context).accent, tracking: -.25)
          : null,
      validator: (v) {
        final value = v?.trim() ?? '';
        if (value.isEmpty) return null;
        final count = int.tryParse(value) ?? 0;
        return count > 0 && count <= max
            ? null
            : context.words.settingsGoalRange(max);
      },
    );
    if (!phone) return field;
    final inputField = Semantics(label: label, child: field);
    final title = ExcludeSemantics(
      child: text(label, 21, tracking: -.2, phone: PhoneText.lead),
    );
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: 20, vertical: large ? 12 : 3),
      child: large
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [title, inputField],
            )
          : Row(
              children: [
                Expanded(flex: 3, child: title),
                const SizedBox(width: 10),
                Expanded(flex: 2, child: inputField),
              ],
            ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final fields = [
      goal(context.words.settingsMinutesADay, minutes, 1440),
      goal(context.words.settingsBooksAYear, books, 1000),
    ];
    final w = context.words;
    return Form(
      key: form,
      child: displayOf(context).mobile
          ? PhoneForm(
              w.clientReadingGoals,
              [
                PhoneGroup(
                  fields,
                  elevated: true,
                  footer: w.clientLeaveAGoalBlankToRemoveIt,
                ),
              ],
              busy: busy,
              onSave: save,
              submit: w.clientSaveGoals,
              error: error,
            )
          : Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                text(
                  context.words.clientReadingGoals,
                  24,
                  bold: true,
                  phone: PhoneText.heading,
                ),
                gap(8),
                text(
                  context.words.clientLeaveAGoalBlankToRemoveIt,
                  16,
                  color: muted,
                  phone: PhoneText.second,
                ),
                ...fields,
                gap(16),
                if (error != null) Text(error!),
                FilledButton(
                  onPressed: busy ? null : save,
                  child: Text(context.words.clientSaveGoals),
                ),
              ],
            ),
    );
  }
}
