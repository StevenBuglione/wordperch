import 'package:flutter/services.dart';

Future<String?> zoneName() =>
    const MethodChannel('wordperch/screen').invokeMethod<String>('zone');
