import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'phone_choice.dart';
import 'phone_rows.dart';

class OptionGroup extends StatelessWidget {
  const OptionGroup(this.children, {this.title, this.note, super.key});
  final String? title, note;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return PhoneGroup(children, title: title, footer: note);
  }
}

class Option extends StatelessWidget {
  const Option(
    this.label, {
    this.hint,
    this.child,
    this.trailing,
    this.onTap,
    super.key,
  });
  final String label;
  final String? hint;
  final Widget? child, trailing;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    if (child case final InlineChoice choice) {
      return choice.phone(label, hint);
    }
    return PhoneRow(label, subtitle: hint, onTap: onTap, trailing: trailing);
  }
}

abstract interface class InlineChoice {
  Widget phone(String label, String? help);
}

class Options<T> extends StatelessWidget implements InlineChoice {
  @override
  Widget phone(String label, String? help) =>
      PhoneChoice(label, values, current, choose, help: help);

  const Options(this.values, this.current, this.choose, {super.key});
  final Map<T, String> values;
  final T current;
  final ValueChanged<T> choose;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Container(
      padding: const EdgeInsets.all(3),
      decoration: pane(fill: tones.ink.withValues(alpha: .06), radius: 22),
      child: Wrap(
        children: [
          for (final entry in values.entries)
            Semantics(
              selected: entry.key == current,
              child: TextButton(
                style: TextButton.styleFrom(
                  backgroundColor: entry.key == current
                      ? tones.ink.withValues(alpha: .17)
                      : Colors.transparent,
                  foregroundColor: tones.ink,
                  minimumSize: const Size(64, 44),
                  visualDensity: VisualDensity.standard,
                  padding: const EdgeInsets.symmetric(horizontal: 14),
                  shape: const StadiumBorder(),
                ),
                onPressed: () => choose(entry.key),
                child: text(
                  entry.value,
                  14,
                  bold: entry.key == current,
                  color: entry.key == current ? white : muted,
                  phone: PhoneText.second,
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class OptionPicker<T> extends StatelessWidget {
  const OptionPicker(
    this.label,
    this.values,
    this.current,
    this.choose, {
    this.hint,
    super.key,
  });
  final String label;
  final String? hint;
  final Map<T, String> values;
  final T current;
  final ValueChanged<T> choose;
  @override
  Widget build(BuildContext context) =>
      PhoneChoice(label, values, current, choose, help: hint);
}
