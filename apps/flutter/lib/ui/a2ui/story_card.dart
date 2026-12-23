import 'dart:async';

import 'package:a2ui_core/a2ui_core.dart';
import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:json_schema_builder/json_schema_builder.dart' show Schema;
import 'package:material_ui/material_ui.dart';

import '../cards/models.dart';

const storyCatalogId = 'https://wordperch.app/a2ui/story/1';

Schema _ref(String name) =>
    Schema.fromMap({r'$ref': 'common_types.json#/\$defs/$name'});

typedef CardBuilder =
    Widget Function(
      ComponentProps props,
      List<Widget> Function(String key) children,
    );

ComponentImplementation storyCard(
  String name,
  CardBuilder build, {
  List<String> values = const [],
  List<String> children = const [],
  List<String> actions = const [],
}) => ComponentImplementation(
  name: name,
  schema: Schema.object(
    properties: {
      for (final key in values) key: CommonSchemasV1.dynamicValue,
      for (final key in children) key: _ref('ChildList'),
      for (final key in actions) key: _ref('Action'),
    },
  ),
  builder: (context, node, props, buildChild) => build(
    props,
    (key) => [for (final child in props.children(key)) buildChild(child)],
  ),
);

extension StoryProps on ComponentProps {
  int whole(String key, [int fallback = 0]) => number(key)?.round() ?? fallback;
  List<Fields> rows(String key) => rowsOf(value(key));
  List<String> words(String key) => list(key).whereType<String>().toList();
  void write(String key, Object? next) => writable(key)?.set(next);
  void send(String key) {
    final run = action(key);
    if (run != null) unawaited(run());
  }
}
