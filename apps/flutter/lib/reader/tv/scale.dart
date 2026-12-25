import 'package:material_ui/material_ui.dart';

class TvScale extends StatelessWidget {
  const TvScale(this.times, {required this.child, super.key});
  final double times;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final data = MediaQuery.of(context);
    return LayoutBuilder(
      builder: (context, box) => FittedBox(
        child: SizedBox(
          width: box.maxWidth / times,
          height: box.maxHeight / times,
          child: MediaQuery(
            data: data.copyWith(
              size: data.size / times,
              devicePixelRatio: data.devicePixelRatio * times,
              padding: data.padding / times,
              viewPadding: data.viewPadding / times,
              viewInsets: data.viewInsets / times,
            ),
            child: child,
          ),
        ),
      ),
    );
  }
}
