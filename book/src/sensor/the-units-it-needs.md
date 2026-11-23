# The units it needs

The [sensor case study](README.md), first part: the units of the [units case study](../units/README.md), and two more.

The units library has lengths, times and temperatures. A sensor needs volts and pascals,
so the example includes the library and adds them, the same way [Case study: units](../units/README.md) made the
others:

```graph
voltage_dims:     { ..no_dims, m: 2, kg: 1, s: -3, A: -1 };
pressure_dims:    { ..no_dims, m: -1, kg: 1, s: -2 };
sensitivity_dims: { ..no_dims, m: 3, s: -1, A: -1 };      // volts per unit of pressure

Voltage:     Quantity & { dims: voltage_dims };
Pressure:    Quantity & { dims: pressure_dims };
Sensitivity: Quantity & { dims: sensitivity_dims };

volt:         { dims: voltage_dims,     scale: 1,        offset: 0, short_name: "V" };
kilopascal:   { dims: pressure_dims,    scale: 1000,     offset: 0, short_name: "kPa" };
volt_per_kpa: { dims: sensitivity_dims, scale: 1 / 1000, offset: 0, short_name: "V/kPa" };

Volts:       Voltage & { unit: volt };
VoltPerKpa:  Sensitivity & { unit: volt_per_kpa };
```

A volt is a kilogram square metre per second cubed per ampere, which is what its `dims`
say. Nothing else about volts is built in.
