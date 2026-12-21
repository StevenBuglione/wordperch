import 'package:flutter/widgets.dart';

class ScrollValue<T> extends StatefulWidget {
  const ScrollValue({
    required this.source,
    required this.read,
    required this.builder,
    this.child,
    super.key,
  });

  final Listenable source;
  final ValueGetter<T> read;
  final ValueWidgetBuilder<T> builder;
  final Widget? child;

  @override
  State<ScrollValue<T>> createState() => _ScrollValueState<T>();
}

class _ScrollValueState<T> extends State<ScrollValue<T>> {
  late T _value;

  @override
  void initState() {
    super.initState();
    _value = widget.read();
    widget.source.addListener(_update);
  }

  @override
  void didUpdateWidget(ScrollValue<T> oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.source != widget.source) {
      oldWidget.source.removeListener(_update);
      widget.source.addListener(_update);
    }
    _value = widget.read();
  }

  void _update() {
    final next = widget.read();
    if (next != _value) setState(() => _value = next);
  }

  @override
  void dispose() {
    widget.source.removeListener(_update);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      widget.builder(context, _value, widget.child);
}
