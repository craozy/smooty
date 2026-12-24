# El pronóstico, desde el módulo del clima

Aprobado por la persona sobre el prototipo (`docs/prototipo/pronostico.html`), con los días en filas.

## Qué se ve

- Tocar el módulo Clima abre un panel que sale de él, como los demás.
- **Ahora:** ícono, temperatura, sensación térmica, máxima y mínima, y un aviso: "Lluvia probable
  desde las 14:00 de mañana". Sin ese dato no se dice nada; con poca probabilidad, se dice cuánta.
- **Datos:** humedad, viento, índice UV y el próximo amanecer o atardecer.
- **Próximas 24 horas:** la curva de la temperatura, y cada tres horas el tiempo y la lluvia.
- **Próximos días:** siete, contando hoy, con la barra de mínima a máxima en una escala común. Tocar
  uno pasa todo lo de arriba a ese día; tocarlo de nuevo vuelve a hoy.

## Cómo

- **Núcleo:** el evento `weather` suma `feels`, `humidity`, `wind`, `offset`, `hours` y `days`, en el
  mismo pedido a Open-Meteo. Lo accesorio puede faltar (`null`); una hora o un día sin temperatura
  corta la lista ahí.
- **Shell:** `panels/weather.js` arma lo que se ve y `panels/WeatherPanel.qml` lo dibuja. Las horas
  son las de la ciudad (`offset`). Si los datos quedaron viejos, se saltean los días que pasaron.

## Qué no

- Alertas oficiales, radar ni varias ciudades.
- Días en columnas: estaba en el prototipo, quedó afuera.
