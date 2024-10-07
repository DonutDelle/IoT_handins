from http import HTTPStatus 
from typing import List 
from flask_openapi3 import OpenAPI, Info, Tag
import paho.mqtt.client as mqtt
import flask
from pydantic import BaseModel, Field
import random

import os

BROKER_URL = os.environ.get('BROKER_URL')
BROKER_PORT = int(os.environ.get('BROKER_PORT', 8883))
CLIENT_USER = os.environ.get("MQTT_USER")
CLIENT_PASS = os.environ.get("MQTT_PASS")

info = Info(title='IoT Sensor API', version='1.0.0') 
app = OpenAPI(__name__, info=info)

data = {
    "co2": 400,
    "tvoc": 0
}

class Sensor(BaseModel):
    type: str = Field("", title="Sensor type", description="Type of sensor (co2 or tvoc)")

@app.get('/api/v1/sensors/air-quality/<string:type>') 
def get_env(path: Sensor): 
    """Get measurement of type"""
    type = path.type
    if type in data:
        response = flask.jsonify({type: data[type]})
        response.headers.add('Access-Control-Allow-Origin', '*')
        return response, HTTPStatus.OK
    else:
        return {}, HTTPStatus.NOT_FOUND
        
@app.route('/') 
def send_static():
    return flask.render_template('index.html')
    
def init_mqtt():
    def mqtt_message_callback(client, userdata, msg):
        data[msg.topic.split('/')[-1]] = int(msg.payload)
    
    CLIENT_ID = f"NurseRedheart-{random.randint(0, 4095)}"
    client = mqtt.Client(client_id=CLIENT_ID)
    client.username_pw_set(CLIENT_USER, CLIENT_PASS)
    client.tls_set()
    err = client.connect(BROKER_URL, BROKER_PORT)
    print(f"Connected to broker with result code {err}")

    client.subscribe('NurseRedheart/co2')
    client.subscribe('NurseRedheart/tvoc')
    client.on_message = mqtt_message_callback

    client.loop_start()


if __name__ == '__main__': 
    init_mqtt()
    app.run(host="0.0.0.0", debug=True) 