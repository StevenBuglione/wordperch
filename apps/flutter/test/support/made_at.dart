import 'package:flutter/widgets.dart';

InspectorSerializationDelegate _json() =>
    InspectorSerializationDelegate(service: WidgetInspectorService.instance);

String? madeIn(Widget widget) {
  if (!debugIsWidgetLocalCreation(widget)) return null;
  final json = widget.toDiagnosticsNode().toJsonMap(_json());
  final made = json['creationLocation'];
  if (made is! Map) return null;
  final file = '${made['file']}'.split('/apps/flutter/').last;
  return file.startsWith(RegExp('lib/|test/')) ? '$file:${made['line']}' : null;
}

const _shared = {
  'lib/ui/typography.dart',
  'lib/ui/press.dart',
  'lib/ui/hold_menu.dart',
};

String madeAt(Element element) {
  String? place;
  bool look(Element ancestor) {
    final made = madeIn(ancestor.widget);
    if (made == null || _shared.contains(made.split(':').first)) return true;
    place = made;
    return false;
  }

  if (look(element)) element.visitAncestorElements(look);
  return place ?? '';
}
