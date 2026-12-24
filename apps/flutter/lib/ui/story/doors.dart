import 'package:flutter/foundation.dart';

typedef StoryDoors = ({
  VoidCallback close,
  VoidCallback read,
  void Function(int chapter, double at) passage,
});
