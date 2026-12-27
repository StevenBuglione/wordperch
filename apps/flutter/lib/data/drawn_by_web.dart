import 'dart:js_interop';

@JS('wordperchWithoutWebGL')
external bool? get _without;

bool get drawnByProcessor => _without ?? false;
