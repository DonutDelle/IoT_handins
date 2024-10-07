co2_min = Number.MAX_VALUE
co2_max = 0

tvoc_min = Number.MAX_VALUE
tvoc_max = 0

function getValue(type) {
    url =  'http://138.68.126.133/api/v1/sensors/air-quality/' + type
    fetch(url)
        .then(data => data.json())
        .then((json) => {
            return json[type]
        })
        .then((value) => {
            console.log(value);

            if (type == "tvoc") {
                document.getElementById("tvoccur").innerText = value
                tvoc_min = Math.min(value, tvoc_min)
                tvoc_max = Math.max(value, tvoc_max)
                document.getElementById("tvocmin").innerText = tvoc_min
                document.getElementById("tvocmax").innerText = tvoc_max
            } else if (type == "co2") {
                document.getElementById("co2cur").innerText = value
                co2_min = Math.min(value, co2_min)
                co2_max = Math.max(value, co2_max)
                document.getElementById("co2min").innerText = co2_min
                document.getElementById("co2max").innerText = co2_max
            }
        }  
    )
}

setInterval(getValue("co2"), 5000);
setInterval(getValue("tvoc"), 5000);
getValue("co2")
getValue("tvoc")