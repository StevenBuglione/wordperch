import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show TextField;

class TypesInto extends InheritedWidget {
  const TypesInto(
    this.field, {
    required this.label,
    required super.child,
    super.key,
  });
  final GlobalKey<EditableTextState> field;
  final String label;

  @override
  bool updateShouldNotify(TypesInto old) => false;
}

typedef TvField = ({String id, String label, String text});

class TvTyping extends ChangeNotifier {
  EditableTextState? _field;
  int _count = 0;
  bool _started = false;
  String? _lent;

  TvField? get value {
    final field = _field;
    if (field == null || !field.mounted) return null;
    final text = field.textEditingValue.text;
    if (text.length > longest) return null;
    return (id: 'field-$_count', label: _lent ?? _label(field), text: text);
  }

  static const longest = 2000;

  bool get lent => _lent != null;

  EditableTextState? get shown => _field?.mounted == true ? _field : null;

  void start() {
    if (_started) return;
    _started = true;
    FocusManager.instance.addListener(_look);
    _look();
  }

  static bool _safe(EditableText field) =>
      !field.obscureText &&
      !field.readOnly &&
      field.keyboardType != TextInputType.visiblePassword &&
      field.keyboardType != TextInputType.number &&
      field.keyboardType != TextInputType.phone &&
      !(field.autofillHints ?? const <String>[]).any(
        const {
          AutofillHints.password,
          AutofillHints.newPassword,
          AutofillHints.oneTimeCode,
        }.contains,
      );

  void _look() {
    final context = FocusManager.instance.primaryFocus?.context;
    final found = context == null || !context.mounted
        ? null
        : context.findAncestorStateOfType<EditableTextState>();
    final page = found == null && context != null && context.mounted
        ? context.getInheritedWidgetOfExactType<TypesInto>()
        : null;
    final asked = found ?? page?.field.currentState;
    final next = asked != null && _safe(asked.widget) ? asked : null;
    _lent = next == null ? null : page?.label;
    if (next == _field) return;
    _field?.widget.controller.removeListener(notifyListeners);
    _field = next;
    if (next != null) {
      _count++;
      next.widget.controller.addListener(notifyListeners);
    }
    notifyListeners();
  }

  static String _label(EditableTextState field) {
    final around = field.context.findAncestorWidgetOfExactType<TextField>();
    final said = around?.decoration;
    final label = said?.labelText ?? said?.hintText ?? '';
    return label.length > 120 ? label.substring(0, 120) : label;
  }

  void write(String id, String text) {
    if (value?.id != id) return;
    shown?.userUpdateTextEditingValue(
      TextEditingValue(
        text: text,
        selection: TextSelection.collapsed(offset: text.length),
      ),
      SelectionChangedCause.keyboard,
    );
  }

  void submit(String id) {
    if (value?.id != id) return;
    final field = shown;
    field?.performAction(field.widget.textInputAction ?? TextInputAction.done);
  }

  @override
  void dispose() {
    if (_started) FocusManager.instance.removeListener(_look);
    _field?.widget.controller.removeListener(notifyListeners);
    _field = null;
    super.dispose();
  }
}
