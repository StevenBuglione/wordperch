import 'package:flutter/material.dart';

import '../data/activity.dart';
import '../kit.dart';
import 'components.dart';
import 'i18n/language.dart';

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
  String? error;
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
      error = null;
    });
    try {
      await widget.activity.goals(
        widget.stats.revision,
        books: int.tryParse(books.text.trim()),
        minutes: int.tryParse(minutes.text.trim()),
      );
      if (mounted) Navigator.pop(context, true);
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          busy = false;
          error = humanError(e);
        });
      }
    }
  }

  Widget goal(String label, TextEditingController input, int max) =>
      TextFormField(
        controller: input,
        enabled: !busy,
        keyboardType: TextInputType.number,
        decoration: InputDecoration(labelText: label),
        validator: (v) {
          final value = v?.trim() ?? '';
          if (value.isEmpty) return null;
          final count = int.tryParse(value) ?? 0;
          return count > 0 && count <= max ? null : 'Choose between 1 and $max';
        },
      );
  @override
  Widget build(BuildContext context) => Form(
    key: form,
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        text(context.words.clientReadingGoals, 24, bold: true),
        gap(8),
        text(context.words.clientLeaveAGoalBlankToRemoveIt, 16, color: muted),
        goal('Minutes a day', minutes, 1440),
        goal('Books a year', books, 1000),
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
