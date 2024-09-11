co2_min = Number.MAX_VALUE
co2_max = 0

tvoc_min = Number.MAX_VALUE
tvoc_max = 0

function getData() {
    url =  'https://ezdata2.m5stack.com/api/v2/bbc495c7cce34ab9bbbc8f45d5bcb536/list'
    fetch(url)
        .then(data => data.json())
        .then((json) => {
            return json['data']['rows'].map((x) => {
                return {
                    name: x['name'],
                    value: x['value']
                }
            })
        })
        .then((data) => {
            if (data[0]['name'] == 'tvoc') {
                return [data[1]['value'], data[0]['value']]
            }
            return [data[0]['value'], data[1]['value']]
        })
        .then(([co2, tvoc]) => {
            console.log(co2, tvoc);
            
            document.getElementById("co2cur").innerText = co2
            document.getElementById("tvoccur").innerText = tvoc

            co2_min = Math.min(co2, co2_min)
            co2_max = Math.max(co2, co2_max)
            tvoc_min = Math.min(tvoc, tvoc_min)
            tvoc_max = Math.max(tvoc, tvoc_max)
            
            document.getElementById("co2min").innerText = co2_min
            document.getElementById("co2max").innerText = co2_max
            document.getElementById("tvocmin").innerText = tvoc_min
            document.getElementById("tvocmax").innerText = tvoc_max
        })
}  

setInterval(getData, 5000);
getData();